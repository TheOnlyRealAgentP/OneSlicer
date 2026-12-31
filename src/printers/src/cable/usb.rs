//! A USB device the system has handed over: on Android the app asks the person, opens it with `UsbManager` and passes on the
//! file descriptor. From there on everything is done here.

use super::Cable;
use super::chips::{Chip, Device, Kind as Sort, Order};
use crate::error::{Error, Kind, Result};
use nusb::transfer::{Buffer, Bulk, ControlIn, ControlOut, ControlType, In, Out, Recipient, TransferError};
use nusb::{Endpoint, Interface, MaybeFuture};
use std::io;
use std::os::fd::OwnedFd;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(5);
/// So many questions for bytes are always on their way, so that nothing gets lost in between.
const READS: usize = 4;

pub struct Usb {
    chip: Chip,
    device: nusb::Device,
    /// they have to stay claimed
    _interfaces: Vec<Interface>,
    input: Endpoint<Bulk, In>,
    output: Endpoint<Bulk, Out>,
    /// what came and was not asked for yet
    rest: Vec<u8>,
    packet: usize,
}

fn broken(e: impl std::fmt::Display) -> Error {
    Error::new(Kind::Unreachable)
        .say("The cable cannot be opened.")
        .hint("Unplug it, plug it in again and try once more.")
        .detail(e.to_string())
}

fn gone(e: TransferError) -> io::Error {
    io::Error::new(if e == TransferError::Cancelled { io::ErrorKind::TimedOut } else { io::ErrorKind::BrokenPipe }, e.to_string())
}

impl Usb {
    /// `fd` belongs to us from now on; Android's own copy stays with `UsbDeviceConnection`.
    pub fn open(fd: OwnedFd) -> Result<Self> {
        let device = nusb::Device::from_fd(fd).wait().map_err(broken)?;
        let about = device.device_descriptor();
        let config = device.active_configuration().map_err(broken)?;
        let interfaces: Vec<_> = config.interface_alt_settings().map(|i| (i.interface_number(), i.class(), i.subclass())).collect();
        let known = Device { vendor: about.vendor_id(), product: about.product_id(), version: about.device_version(), interfaces };
        let chip = Chip::of(&known).ok_or_else(|| {
            Error::new(Kind::Unsupported)
                .say("This is no printer the program can talk to over a cable.")
                .hint("It has to be a board with Marlin, on a chip such as CH340, CP2102 or FT232, or with its own USB.")
                .detail(format!("{:04x}:{:04x}", known.vendor, known.product))
        })?;
        let mut claimed = Vec::new();
        let mut ends = None;
        for (number, class, _) in &known.interfaces {
            // of a board with its own USB only the two for the serial port; a memory card beside it is not ours
            if matches!(chip, Chip::Acm { control } if *number != control && *class != 10) {
                continue;
            }
            let interface = device.detach_and_claim_interface(*number).wait().map_err(broken)?;
            let bulk: Vec<u8> = interface
                .descriptor()
                .into_iter()
                .flat_map(|d| {
                    d.endpoints()
                        .filter(|e| e.transfer_type() == nusb::descriptors::TransferType::Bulk)
                        .map(|e| e.address())
                        .collect::<Vec<_>>()
                })
                .collect();
            let find = |input: bool| bulk.iter().copied().find(|a| (a & 0x80 != 0) == input);
            if ends.is_none()
                && let (Some(input), Some(output)) = (find(true), find(false))
            {
                ends = Some((
                    interface.endpoint::<Bulk, In>(input).map_err(broken)?,
                    interface.endpoint::<Bulk, Out>(output).map_err(broken)?,
                ));
            }
            claimed.push(interface);
        }
        let (input, output) = ends.ok_or_else(|| broken("no pipes for data"))?;
        let packet = input.max_packet_size();
        let mut out = Self { chip, device, _interfaces: claimed, input, output, rest: Vec::new(), packet };
        chip.begin().iter().chain(&chip.speed(115_200)).try_for_each(|order| out.order(order)).map_err(broken)?;
        for _ in 0..READS {
            out.input.submit(Buffer::new(packet));
        }
        Ok(out)
    }

    fn order(&self, order: &Order) -> std::result::Result<(), TransferError> {
        let control_type = if order.kind == Sort::Vendor { ControlType::Vendor } else { ControlType::Class };
        let recipient = if order.interface { Recipient::Interface } else { Recipient::Device };
        let Order { request, value, index, .. } = *order;
        if order.answer > 0 {
            return self
                .device
                .control_in(ControlIn { control_type, recipient, request, value, index, length: order.answer }, PATIENCE)
                .wait()
                .map(drop);
        }
        self.device.control_out(ControlOut { control_type, recipient, request, value, index, data: &order.data }, PATIENCE).wait()
    }
}

impl Cable for Usb {
    fn read(&mut self, out: &mut [u8], wait: Duration) -> io::Result<usize> {
        if self.rest.is_empty() {
            let Some(done) = self.input.wait_next_complete(wait) else { return Ok(0) };
            done.status.map_err(gone)?;
            self.rest = self.chip.plain(&done.buffer[..done.actual_len.min(done.buffer.len())], self.packet);
            self.input.submit(Buffer::new(self.packet));
        }
        let count = self.rest.len().min(out.len());
        out[..count].copy_from_slice(&self.rest[..count]);
        self.rest.drain(..count);
        Ok(count)
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let mut buffer = Buffer::new(bytes.len());
        buffer.extend_from_slice(bytes);
        self.output.transfer_blocking(buffer, PATIENCE).status.map_err(gone)
    }

    fn speed(&mut self, speed: u32) -> io::Result<()> {
        self.chip.speed(speed).iter().try_for_each(|order| self.order(order)).map_err(gone)
    }

    fn any_speed(&self) -> bool {
        matches!(self.chip, Chip::Acm { .. })
    }
}
