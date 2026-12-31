---
title: What it costs
about: What a 3D print costs in OneSlicer: filament by brand, electricity, wear, failed prints and your time, how each number is made and how exact it is.
---
The page **What it costs** shows how much money goes into a print, and into what. After slicing, the preview has a line **Cost** with the sum. Press it. Everything is worked out on your device. No prices are looked up, and nothing is sent.

![Two lines of the page What it costs: the filament with the price of the spool, and the electricity with its watts, hours and price](pictures/cost.webp "Each line says how it was worked out and where its numbers are from.")

## Your first exact number {#first}

At the start the page uses typical prices, and it says so. Two numbers make it yours:

1. Press **Enter what you paid** at the filament, and type the price of the spool. If it doesn't hold 1000 g, change **Filament on the spool** too.
2. Press **Electricity** and type what a kWh costs you. It is on your electricity bill.

Both are kept on this device and used for every print from then on.

The switch below, for example "For all Inland PLA", says that the price counts for all colors of it. It is on at the start. Switch it off when one spool had a price of its own, such as a silk or glow filament.

## How each number is made {#how}

| Line | How it is worked out | Where the number is from |
|---|---|---|
| Filament | grams × price of the spool ÷ grams on the spool | the grams from slicing, the price from you, or a typical one |
| Electricity | watts × hours, and the heating up, × price of a kWh | the hours from slicing, the watts estimated or from you |
| Wear of the printer | price of the printer ÷ hours it lasts, and parts for 1000 hours | from you; off until you fill it in |
| Failed prints | a share of filament, electricity and wear | from you; off until you fill it in |
| Your time | minutes × what an hour is worth to you | from you; off until you fill it in |
| Other things | glue, screws, packing | from you; off until you fill it in |

In Easy the last four are behind **More**.

An example with one filament: 14.5 g from a spool of 1 kg for $21.50 are 14.5 × 21.50 ÷ 1000 = $0.31.

Open the line of a filament to see what the grams went into: model, supports, brim, skirt, what is purged when the color changes, and the purge tower.

A price that nobody knows is never counted as zero. The page then says what is missing, for example "Without electricity: no price yet."

## Typical price {#typical}

Many filament presets carry a price for 1 kg, set by the people who made the preset. The program takes it only when it is believable, and only for US dollars, euros, British pounds, Swiss francs, Canadian and Australian dollars. The number is the same in all of them, so it is a rough guide and not the price in your shop.

For electricity there is one typical price: 0.18 dollars for a kWh in the US. That is the average for homes that the [U.S. Energy Information Administration](https://www.eia.gov/outlooks/steo/report/elec_coal_renew.php) expects for 2026. In other countries the page asks you.

## How good is the estimate of the watts? {#watts}

No printer tells the program how much it draws. So the watts are estimated from the size of the plate and the temperatures of plate, nozzle and chamber.

- The estimate can be off by a third.
- For large printers, with a plate from 300 mm, it is probably too low, by a quarter or more. The page says so there.
- What isn't in it: lamps, filament dryers, and a box for several spools.

Electricity is usually a small part of the cost, so even a wrong estimate changes the sum by little. A part of 14.5 g that prints for half an hour on a Creality K1C takes about 0.05 kWh. At 18 cents that is less than one cent, beside about 30 cents for the filament.

### Measure it {#measure}

A plug that measures costs little and gives you the real number:

1. Put it between the wall and the printer.
2. Set its counter to zero and make one whole print, with heating up.
3. Read the kWh. Multiply by 1000 and divide by the hours of the print. That is the average in watts.
4. Type it into **Average while printing** under **Electricity**.

For example, 0.45 kWh in 5 hours are 90 watts.

Measure once for each kind of material. ABS needs far more than PLA, because the plate is hotter. The heating up is in your number then, so the program doesn't add it again.

## Each part {#parts}

With several different parts on the plate, **Each part** shares the sum by weight, supports included. Copies are counted together, with the price of one.

With one filament this is exact. With several filaments it is only about right: an expensive filament in one part is spread over all of them, and nobody can say which part a purge belongs to. If you need it exactly, slice each part on a plate of its own.

## Where money is wasted {#waste}

When supports or color changes take more than a fifth of the filament, the page says how much that is in grams and in money, and offers what helps: **Change the supports** or **Change what is purged**. See [supports](supports.md#without) and [less waste](less-waste.md).

## A selling price {#selling}

**On top of the total** adds a share in percent, and the page shows the **Selling price**. Fill in wear, failed prints and your time first. Without them you sell below what it costs you. For most small prints your own time is the largest part.

## Take it along {#export}

- **Save as a table (CSV)** writes a file that every spreadsheet opens: the item, the amount, how it was worked out, and where the number is from. Numbers are written the way your country does it.
- **Copy as text** puts the same list into the clipboard, for a message or an invoice.

## Price in a preset {#preset-price}

A filament preset can carry a [price](settings.md#filament_cost) of its own, and a printer preset the [Time cost](settings.md#time_cost) of an hour. If the time cost is set, the page takes it for the wear of the printer and doesn't calculate it from the price.
