#include "Slicer.hpp"
#include "Strength.hpp"
#include "Cost.hpp"
#include "FileCheck.hpp"
#include "MemNote.hpp"
#include "ImexPlate.hpp"
#include "Thumbnails.hpp"

#include <boost/filesystem.hpp>
#include <boost/log/trivial.hpp>

#include "Core.hpp"
#include "Host.hpp"
#include "I18n.hpp"
#include "Plater.hpp"
#include "PluginMaker.hpp"
#include "PrimeTower.hpp"
#include "Preview.hpp"
#include "libslic3r/BeltTransform.hpp"
#include "libslic3r/BuildVolume.hpp"
#include "libslic3r/Utils.hpp"
#include "slic3r/GUI/GUI_App.hpp"
#include "slic3r/GUI/I18N.hpp"
#include "slic3r/GUI/format.hpp"

namespace fs = boost::filesystem;
using namespace Slic3r;

namespace orca {

// auto re-slice state (see schedule_auto_reslice_if_needed)
const Calib_Params &calib_params();
void calib_before_slice();
static std::atomic<bool> g_preview_shown{false};
static std::atomic<bool> g_reslice_after_cancel{false};
static std::atomic<unsigned> g_reslice_generation{0};


Slicer &Slicer::get()
{
    static Slicer s;
    return s;
}

PlateSlice *Slicer::slice(int plate)
{
    if (plate < 0) return nullptr;
    // The slicing thread, the backup and the 3D view all ask here. Two that asked for a new plate at the same moment both made its
    // entry, and the first one went on with the one the second had thrown away: a crash at the first slicing.
    std::lock_guard<std::mutex> l(m_slices_mutex);
    if (size_t(plate) >= m_slices.size()) m_slices.resize(plate + 1);
    if (!m_slices[plate]) m_slices[plate] = std::make_unique<PlateSlice>();
    return m_slices[plate].get();
}

PlateSlice *Slicer::current(int plate)
{
    std::lock_guard<std::recursive_mutex> lock(Core::get().mutex);
    Plater &p = Plater::get();
    if (plate < 0 || plate >= int(p.plates.size())) return nullptr;
    PlateSlice *ps = slice(plate);
    if (!ps->valid || !ps->print) return nullptr;
    if (p.opened_file()) return plate == 0 ? ps : nullptr;   // its state says that it still stands for itself
    if (!p.plates[plate].slice_valid || ps->settings != Core::settings_mark(Core::get().preset_bundle->full_config())) return nullptr;
    return ps;
}

bool Slicer::start(int plate)
{
    if (m_running) return false;
    if (m_thread.joinable()) m_thread.join();
    std::vector<int> plates;
    Plater &p = Plater::get();
    if (plate < 0) for (int i = 0; i < int(p.plates.size()); ++i) plates.push_back(i);
    else plates.push_back(plate);
    m_cancel = false;
    m_running = true;
#if defined(__EMSCRIPTEN__) && !defined(__EMSCRIPTEN_PTHREADS__)
    run(plates);   // a web page without shared memory has one thread
#else
    m_thread = std::thread([this, plates] { run(plates); });
#endif
    return true;
}

void Slicer::forget()
{
    std::scoped_lock l(result_mutex, m_slices_mutex);   // a slice that is just being finished comes first, and then it does not count either
    for (auto &ps : m_slices)
        if (ps) ps->valid = false;
}

void Slicer::cancel()
{
    m_cancel = true;
    plugins_cancel_slicing();
    std::lock_guard<std::mutex> l(result_mutex);
    if (m_current) m_current->cancel();
}

namespace {
using GUI::wxGetApp;
using GUI::format;
// Plater::post_process_string_object_exception, compiled from upstream: which filament does not suit the plate type
struct SliceText { void post_process_string_object_exception(StringObjectException &err); };
#include "slic3r/GUI/Arrange.inc.text"
std::string slice_text(StringObjectException x) { SliceText().post_process_string_object_exception(x); return x.string; }
} // namespace

// A plugin works on a step after the slicer counts it as done. When it fails, is stopped or the slicing is canceled, the
// step may be changed by half: without this the next slicing would go on from there, without the plugin and without a word.
void Slicer::start_over(PlateSlice &ps)
{
    std::lock_guard<std::mutex> l(result_mutex);
    m_current = nullptr;
    if (!plugin_took_part() || !ps.print) return;
    ps.print->clear();
    ps.valid = false;
}

// The print gets the plate as it stands and these settings (Plater::priv::update_background_process). The core is locked.
static void apply_plate(Print &print, int plate, DynamicPrintConfig &config)
{
    Core   &core  = Core::get();
    Plater &p     = Plater::get();
    Model  &model = p.model();
    // Plater::priv::update_print_volume_state with the plate's shape
    Vec3d origin = p.plate_origin(plate);
    Pointfs shape = p.bed_shape();
    for (Vec2d &v : shape) v += Vec2d(origin.x(), origin.y());
    BuildVolume build_volume(shape, p.printable_height(), {}, {});
    build_volume.set_open_edge(BeltTransformPipeline::infinite_axis_edge(core.preset_bundle->printers.get_edited_preset().config));
    model.update_print_volume_state(build_volume);
    // instances of the other plates are not printed on this one
    for (int oi = 0; oi < int(model.objects.size()); ++oi)
        for (int ii = 0; ii < int(model.objects[oi]->instances.size()); ++ii)
            if (!p.plates[plate].instances.count({oi, ii})) model.objects[oi]->instances[ii]->print_volume_state = ModelInstancePVS_Fully_Outside;
    model.curr_plate_index = plate;
    print.set_plate_origin(origin);
    print.set_plate_name(p.plates[plate].name);
    print.set_check_multi_filaments_compatibility(core.app_config->get("enable_high_low_temp_mixed_printing") == "false");
    {   // Plater::reslice: the PA pattern's G-code for this plate
        const int keep = p.current_plate;
        p.current_plate = plate;
        calib_before_slice();
        p.current_plate = keep;
    }
    print.set_calib_params(calib_params());   // the calibration test of the project (Plater::calib_*)
    print.apply(model, config);
    print.is_BBL_printer() = core.preset_bundle->is_bbl_vendor();
}

// Presets that don't allow what they ask for: the print would be refused, and the setting that is in the way means nothing for it. It is changed for
// this print file alone, and the person is told.
struct Cure { const char *refused, *key; bool value; const char *says; };
static const Cure CURES[] = {
    // Flashforge Adventurer, Eryone ER20, Anycubic Kobra 2 Pro, ...
    {"use_relative_e_distances=1", "use_relative_e_distances", true,
     L("This print file counts the filament anew in each move (relative extrusion), because a prime tower needs that. The printer's preset says otherwise.")},
    // Lulzbot Taz Pro S: one nozzle can't be parked while another one prints
    {"Ooze prevention is only supported with the wipe tower", "ooze_prevention", false,
     L("Ooze prevention is left out of this print file: with one nozzle and a prime tower there is no other nozzle that could drip.")},
};

// What to change, where the message alone does not say it
static std::string way_out(const StringObjectException &err, const DynamicPrintConfig &config)
{
    // the standard preset of a LONGER LK10 with a 0.2 nozzle has it: 0.2 mm wide, 0.2 mm high
    if (err.string.find("Line width too small") == std::string::npos || !config.has(err.opt_key)) return {};
    const double nozzle = config.opt_float("nozzle_diameter", 0), width = config.get_abs_value(err.opt_key, nozzle), high = config.opt_float("layer_height");
    return "\n" + GUI::format(_u8L("The lines are %1% mm wide and the layers %2% mm high. A line has to be wider than its layer is high: choose a layer height of %3% mm or less."), width, high,
                             std::floor(nozzle * 75.) / 100.);
}

// per plate: apply the model and the full config plus the plate's settings, validate, process, export the G-code
// (Plater::priv::update_background_process + BackgroundSlicingProcess::process_fff, as the CLI does it per plate)
void Slicer::run(std::vector<int> plates)
{
    Core &core = Core::get();
    Plater &p = Plater::get();
    int n = 0;
    for (int plate : plates) {
        if (m_cancel) break;
        PlateSlice *ps = slice(plate);
        unsigned change = 0;   // the plate's last change that this slice knows of
        size_t   settings = 0;
        json ev = {{"plate", plate}, {"index", n++}, {"count", plates.size()}};
        plugins_slice_begin();
        std::vector<const Cure *> cures;
        auto plate_config = [&] {
            DynamicPrintConfig config = core.preset_bundle->full_config(false);
            strength_of_others(config);
            config.apply(p.plates[plate].config);
            for (const Cure *c : cures) config.set_key_value(c->key, new ConfigOptionBool(c->value));
            return config;
        };
        try {
            {
                std::lock_guard<std::recursive_mutex> lock(core.mutex);
                if (!ps->print) ps->print = std::make_unique<Print>();
                Print &print = *ps->print;
                DynamicPrintConfig config = plate_config();
                apply_plate(print, plate, config);
                change   = p.plates[plate].slice_valid.change();
                settings = Core::settings_mark(core.preset_bundle->full_config());
                if (print.empty()) {
                    ev["state"] = "empty";
                    ev["text"] = _u8L("Nothing to be sliced, either the print is empty or no object is fully inside the print volume.");
                    Host::event("slice", ev);
                    continue;
                }
                std::vector<StringObjectException> warnings;
                StringObjectException err = print.validate(&warnings);
                for (const Cure &c : CURES) {
                    if (err.string.find(c.refused) == std::string::npos || config.opt_bool(c.key) == c.value) continue;
                    cures.push_back(&c);
                    config = plate_config();
                    warnings.clear();
                    apply_plate(print, plate, config);
                    err = print.validate(&warnings);
                }
                if (!err.string.empty()) {
                    ev["state"] = "error";
                    ev["text"] = slice_text(err) + way_out(err, config);
                    Host::event("slice", ev);
                    continue;
                }
                json w = json::array();
                for (auto &x : warnings) w.push_back(slice_text(x));
                for (const Cure *c : cures) w.push_back(_u8L(c->says));
                ev["warnings"] = w;
                print.set_status_callback([ev](const PrintBase::SlicingStatus &s) {   // from several threads: see run_compare
                    json e = ev;
                    e["state"] = "progress";
                    e["percent"] = s.percent;
                    e["text"] = s.text;
                    if (s.flags & (PrintBase::SlicingStatus::UPDATE_PRINT_STEP_WARNINGS | PrintBase::SlicingStatus::UPDATE_PRINT_OBJECT_STEP_WARNINGS)) {
                        e["state"] = "warning";
                        e["level"] = int(s.warning_level);
                    }
                    Host::event("slice", e);
                });
                Model::setExtruderParams(config, int(core.preset_bundle->filament_presets.size()));
                Model::setPrintSpeedTable(config, print.config());
                std::lock_guard<std::mutex> l(result_mutex);
                print.restart();   // BackgroundSlicingProcess::stop: a print that was stopped would stop again at once
                if (m_cancel) throw CanceledException();   // stopped before there was a print to tell
                m_current = &print;
                if (m_cancel) print.cancel();   // stopped since: cancel() had no print to stop yet
            }
            ev["state"] = "progress";
            ev["percent"] = 0;
            ev["text"] = _u8L("Slicing");
            Host::event("slice", ev);
            MEM_NOTE("before slicing");
            try {
                ps->print->process();
            } catch (const SlicingError &) {
                // the tower came out larger than it was guessed, and stood over the edge: now its size is known, and it is moved once
                {
                    std::lock_guard<std::recursive_mutex> lock(core.mutex);
                    Vec2f moved;
                    if (m_cancel || !put_real_tower_on_plate(*ps->print, plate, moved)) throw;
                    DynamicPrintConfig config = plate_config();
                    apply_plate(*ps->print, plate, config);
                    if (!ps->print->validate().string.empty()) {   // a part is in the way there
                        move_wipe_tower(plate, -moved);
                        throw;
                    }
                    change   = p.plates[plate].slice_valid.change();   // it is this place that is sliced now
                    settings = Core::settings_mark(core.preset_bundle->full_config());
                }
                ps->print->process();
            }
            MEM_NOTE("sliced");
            if (m_cancel) throw CanceledException();
            fs::path out = fs::path(temporary_dir()) / ("plate_" + std::to_string(plate + 1) + ".gcode");
            // the thumbnails the printer profile asks for (Plater::priv::generate_thumbnails via the thumbnail callback)
            ThumbScene scene;
            {
                std::lock_guard<std::recursive_mutex> lock(core.mutex);
                scene = thumb_scene(plate);
            }
            ThumbnailsGeneratorCallback thumbnail_cb = [scene](const ThumbnailsParams &params) { return render_thumbnails(scene, params); };
            {
                std::lock_guard<std::mutex> l(result_mutex);
                // BackgroundSlicingProcess::process_fff: a finished print is not exported again (GCode::do_export
                // returns early on a done step), its previous G-code file is processed instead
                if (ps->print->finished() && ps->valid && fs::exists(out)) {
                } else if (ps->print->finished() && fs::exists(out)) {
                    ps->result.reset();
                    ps->preview.reset();
                    ps->print->export_gcode_from_previous_file(out.string(), &ps->result, thumbnail_cb);
                    ps->gcode_path = out.string();
                } else {
                    ps->result.reset();
                    ps->preview.reset();
                    ps->gcode_path = ps->print->export_gcode(out.string(), &ps->result, thumbnail_cb);
                    // BackgroundSlicingProcess::process_fff: for Bambu printers the plugins finish the file here, before
                    // the preview reads it; for all others on a copy when it is saved or sent
                    std::string name = ps->gcode_path;
                    if (ps->print->is_BBL_printer() && !plugins_finish_gcode(ps->gcode_path, true, "File", name, ps->print->full_print_config()).empty())
                        ps->print->reload_gcode_moves(&ps->result);
                }
                MEM_NOTE("print file written", ps->result.moves.size());
                if (!ps->result.moves.empty()) ps->layers = ps->result.moves.back().layer_id + 1;   // "total layer number" in the print file; the moves go to the preview
                if (!ps->preview) ps->preview = PreviewData::take(ps->result);
                if (m_cancel) throw CanceledException();   // it belongs to a project that is closed
                ps->valid = true;
                ps->settings = settings;
                ps->result_id++;
            }
            MEM_NOTE("preview data", ps->preview->vertices.size());
            return_freed_memory();
            MEM_NOTE("memory given back");
            const PrintStatistics &st = ps->print->print_statistics();
            ev["state"] = "done";
            // looked through as a printer would read it, before anybody can send it
            ps->check   = file_check(ps->gcode_path, &m_cancel);
            ps->allowed = false;
            ev["check"] = ps->check;
            ev["percent"] = 100;
            ev["conflict"] = ps->print->get_conflict_string();
            ev["time"] = ps->result.print_statistics.modes[0].time;
            ev["weight"] = st.total_weight;
            ev["filament_m"] = st.total_used_filament / 1000.;
            ev["cost"] = st.total_cost;
            ev["layers"] = ps->layers;
            {
                std::lock_guard<std::mutex> l(result_mutex);
                ev["cost_facts"] = cost_facts(*ps, plate);
            }
            {
                std::lock_guard<std::recursive_mutex> lock(core.mutex);
                if (m_cancel) throw CanceledException();   // a new project was started meanwhile (Plater::reset_project)
                // changed while it was being sliced: the result is shown, but it is an old one
                const bool now = plate < int(p.plates.size()) && p.plates[plate].slice_valid.change() == change;
                if (now) p.plates[plate].slice_valid = true;
                ev["outdated"] = !now;
                ++p.revision;   // the 3D view shows the real prime tower (load_real_wipe_tower_preview)
            }
            Preview::get().result_changed(plate);
            Host::event("slice", ev);
        } catch (const CanceledException &) {
            start_over(*ps);
            ev["state"] = "canceled";
            Host::event("slice", ev);
            break;
        } catch (const SlicingErrors &ex) {   // what went wrong with which part; its own text is only "Errors"
            ev["state"] = "error";
            ev["text"] = ps->print->slicing_errors_message(ex);
            Host::event("slice", ev);
        } catch (const std::exception &ex) {
            start_over(*ps);
            ev["state"] = m_cancel ? "canceled" : "error";   // a plugin that was stopped because of it
            ev["text"]  = plugin_error_text(ex.what());
            if (const json t = plugin_trouble(ex.what()); !t.is_null()) ev["plugin"] = t;
            Host::event("slice", ev);
            if (m_cancel) break;
        }
        std::lock_guard<std::mutex> l(result_mutex);
        m_current = nullptr;
    }
    {
        std::lock_guard<std::mutex> l(result_mutex);
        m_current = nullptr;
    }
    m_running = false;
    Host::event("slice_finished", {{"canceled", bool(m_cancel)}});
    if (g_reslice_after_cancel.exchange(false)) {
        std::lock_guard<std::recursive_mutex> l(Core::get().mutex);
        schedule_auto_reslice_if_needed();
    }
}

// "Compare": the plate with other settings, sliced beside everything. The project, its presets and the slice it has stay as they are, and nothing
// but the numbers is kept. One at a time: whoever compares asks for the next one when this one has come.
bool Slicer::compare(int plate, const std::string &preset, const json &values, const json &drop, const json &mark)
{
    if (m_running) return false;
    if (m_thread.joinable()) m_thread.join();
    m_cancel  = false;
    m_running = true;
#if defined(__EMSCRIPTEN__) && !defined(__EMSCRIPTEN_PTHREADS__)
    run_compare(plate, preset, values, drop, mark);
#else
    m_thread = std::thread([this, plate, preset, values, drop, mark] { run_compare(plate, preset, values, drop, mark); });
#endif
    return true;
}

void Slicer::run_compare(int plate, std::string preset, json values, json drop, json mark)
{
    Core      &core = Core::get();
    Plater    &p    = Plater::get();
    json       ev   = {{"plate", plate}, {"id", mark}};
    const fs::path out = fs::path(temporary_dir()) / "compare.gcode";
    PlateSlice ps;   // lives longer than m_current points to its print, also when something is thrown
    plugins_slice_begin();
    try {
        ps.print = std::make_unique<Print>();
        Print &print = *ps.print;
        {
            std::lock_guard<std::recursive_mutex> lock(core.mutex);
            if (plate < 0 || plate >= int(p.plates.size())) throw std::runtime_error("no such plate");
            DynamicPrintConfig config = core.preset_bundle->full_config(false);
            strength_of_others(config);
            if (!preset.empty()) {
                const Preset *other = core.preset_bundle->prints.find_preset(preset, false, true);
                if (!other) throw std::runtime_error("no such preset: " + preset);
                config.apply(other->config);
            }
            ConfigSubstitutionContext strict(ForwardCompatibilitySubstitutionRule::Disable);
            // some settings have a value for each nozzle: those come as a list
            for (const auto &[key, value] : values.items()) {
                std::string text = value.is_string() ? value.get<std::string>() : std::string();
                if (value.is_array()) for (const json &v : value) text += (text.empty() ? "" : ",") + v.get<std::string>();
                config.set_deserialize(key, text, strict);
            }
            config.apply(p.plates[plate].config);
            if (config.opt_bool("enable_prime_tower")) place_wipe_tower(config, plate);   // it may be off now, and then it has no place yet
            // what a part has for itself is out of the way while the plate is copied, and nobody notices
            std::vector<std::pair<ModelConfig *, ModelConfig>> kept;
            if (drop.is_array() && !drop.empty())
                for (ModelObject *o : p.model().objects) {
                    const auto less = [&](ModelConfig &c) {
                        if (std::none_of(drop.begin(), drop.end(), [&](const json &k) { return c.has(k.get<std::string>()); })) return;
                        kept.emplace_back(&c, c);
                        for (const json &k : drop) c.erase(k.get<std::string>());
                    };
                    less(o->config);
                    for (ModelVolume *v : o->volumes) if (v->is_model_part()) less(v->config);
                }
            ScopeGuard back([&] { for (auto &[c, was] : kept) c->assign_config(was); });
            apply_plate(print, plate, config);
            if (print.empty()) throw std::runtime_error(_u8L("Nothing to be sliced, either the print is empty or no object is fully inside the print volume."));
            if (StringObjectException err = print.validate(); !err.string.empty()) throw std::runtime_error(slice_text(err));
            // several threads call this at once when there are several parts: each makes a note of its own, the shared one is never changed
            print.set_status_callback([ev](const PrintBase::SlicingStatus &s) {
                json e = ev;
                e["state"] = "progress";
                e["percent"] = s.percent;
                Host::event("compare", e);
            });
            Model::setExtruderParams(config, int(core.preset_bundle->filament_presets.size()));
            Model::setPrintSpeedTable(config, print.config());
            std::lock_guard<std::mutex> l(result_mutex);
            if (m_cancel) throw CanceledException();
            m_current = &print;
            if (m_cancel) print.cancel();
        }
        print.process();
        if (m_cancel) throw CanceledException();
        print.export_gcode(out.string(), &ps.result, nullptr);
        if (!ps.result.moves.empty()) ps.layers = ps.result.moves.back().layer_id + 1;
        ev["state"]      = "done";
        ev["time"]       = ps.result.print_statistics.modes[0].time;
        ev["cost_facts"] = cost_facts(ps, plate);
    } catch (const CanceledException &) {
        ev["state"] = "canceled";
    } catch (const std::exception &ex) {
        ev["state"] = m_cancel ? "canceled" : "error";
        ev["text"]  = plugin_error_text(ex.what());
    }
    {
        std::lock_guard<std::mutex> l(result_mutex);
        m_current = nullptr;
    }
    ps = PlateSlice();
    boost::system::error_code ec;
    fs::remove(out, ec);
    return_freed_memory();
    m_running = false;
    Host::event("compare", ev);
}

// --- Plater::priv::schedule_auto_reslice_if_needed / trigger_auto_reslice_now (Preferences: Auto slice after changes)

namespace {

bool can_auto_reslice()
{
    AppConfig *cfg = Core::get().app_config.get();
    if (cfg == nullptr || !cfg->get_bool("auto_slice_after_change") || !g_preview_shown) return false;
    Plater &p = Plater::get();
    if (p.model().objects.empty() || p.current_plate >= int(p.plates.size()) || p.plates[p.current_plate].instances.empty()) return false;
    return true;
}

void trigger_auto_reslice_now()
{
    std::lock_guard<std::recursive_mutex> l(Core::get().mutex);
    if (!can_auto_reslice() || Slicer::get().running()) return;
    if (Slicer::get().start(Plater::get().current_plate)) Host::event("slice_started", {{"plate", Plater::get().current_plate}});
}

int auto_slice_delay_seconds()
{
    long delay_seconds = 0;
    try { delay_seconds = std::stol(Core::get().app_config->get("auto_slice_change_delay_seconds")); } catch (...) {}
    return int(std::clamp<long>(delay_seconds, 0, std::numeric_limits<int>::max() / 1000));
}
} // namespace

void schedule_auto_reslice_if_needed()
{
    if (!can_auto_reslice()) return;
    if (Slicer::get().running()) {   // restart once the current slice stops, and cancel it now
        g_reslice_after_cancel = true;
        Slicer::get().cancel();
        return;
    }
    const unsigned gen = ++g_reslice_generation;
    const int delay = auto_slice_delay_seconds();
    std::thread([gen, delay] {
        std::this_thread::sleep_for(std::chrono::milliseconds(delay > 0 ? delay * 1000 : 100));
        if (gen == g_reslice_generation) trigger_auto_reslice_now();
    }).detach();
}

static json slice(const json &a)
{
    int plate = a.value("plate", Plater::get().current_plate);
    std::vector<int> plates;
    if (plate >= 0) plates.push_back(plate);
    else for (int i = 0; i < int(Plater::get().plates.size()); ++i) plates.push_back(i);
    if (Core::get().preset_bundle->is_bbl_vendor()) ask_about_scripts(Core::get().full_config());   // they work on the file right after slicing
    if (!imex_pre_slice_check(plates)) return json{{"canceled", true}};   // back to the 3D view (select_view_3D("3D"))
    // A prime tower that no longer fits its plate is moved when the 3D view draws the next picture (GLCanvas3D::reload_scene). Whoever presses
    // Slice before that, right after another printer was chosen, would get an error for it.
    wipe_tower_volumes();
    return Slicer::get().start(plate);
}

// {plate, id, preset (none: the one that is set, with its changes), values {key: text}, drop [keys: what parts have for themselves does not count]}: the answer comes as the event "compare"
static json compare(const json &a)
{
    return Slicer::get().compare(a.value("plate", Plater::get().current_plate), a.value("preset", std::string()), a.value("values", json::object()), a.value("drop", json::array()), a.value("id", json()));
}

static json slice_cancel(const json &)
{
    Slicer::get().cancel();
    return true;
}

// export the last G-code of a plate to a path (the app copies it to the user's chosen document)
static json export_gcode(const json &a)
{
    int plate = a.value("plate", Plater::get().current_plate);
    PlateSlice *ps = Slicer::get().current(plate);
    if (!ps) throw CommandError(_u8L("The plate is not sliced"));
    if (!a.value("asked", false)) before_it_leaves(*ps);   // the web page asks on its own card
    std::string dest = str_arg(a, "path");
    std::string err;
    if (copy_file(ps->gcode_path, dest, err, false) != SUCCESS) throw CommandError(err);
    // BackgroundSlicingProcess::finalize_gcode: scripts and plugins work on the copy
    std::string name = dest;
    try {
        finish_copy(*ps, dest, "File", name);
    } catch (...) {
        boost::system::error_code ec;
        fs::remove(dest, ec);
        throw;
    }
    return dest;
}

// the file name the desktop proposes (Print::output_filename, from filename_format)
static json gcode_name(const json &a)
{
    if (const auto *file = Plater::get().opened_file()) return file->name;
    int plate = a.value("plate", Plater::get().current_plate);
    PlateSlice *ps = Slicer::get().slice(plate);
    if (!ps || !ps->print) return "plate.gcode";
    try {
        return fs::path(ps->print->output_filename()).filename().string();
    } catch (...) {
        return "plate_" + std::to_string(plate + 1) + ".gcode";
    }
}

// "Save to card or stick": what goes on it. A Bambu printer reads the sliced 3MF, all others the G-code.
static json card_file(const json &a)
{
    int plate = a.value("plate", Plater::get().current_plate);
    if (!Slicer::get().current(plate)) throw CommandError(_u8L("The plate is not sliced"));
    std::string name = gcode_name(a).get<std::string>();
    // (an opened print file goes on it as it is, unless it says itself that it is for such a printer)
    const auto *file = Plater::get().opened_file();
    if (!Core::get().preset_bundle->is_bbl_vendor() || (file && !file->for_this_printer())) return {{"name", name}, {"cmd", "slice.export_gcode"}};
    return {{"name", fs::path(name).stem().string() + ".gcode.3mf"}, {"cmd", "project.export_sliced"}};
}

static Commands reg({
    {"slice.start", slice},
    {"slice.preview_shown", [](const json &a) -> json { g_preview_shown = a.value("shown", false); return nullptr; }},
    {"slice.cancel", slice_cancel},
    {"compare.slice", compare},
    {"slice.export_gcode", export_gcode},
    {"slice.gcode_name", gcode_name},
    {"slice.card_file", card_file},
});

} // namespace orca
