// The prime (wipe) tower of each plate in the 3D view: where it goes (PartPlateList::set_default_wipe_tower_pos_for_plate,
// the clamp of GLCanvas3D::reload_scene), what it looks like (GLVolumeCollection::load_wipe_tower_preview /
// load_real_wipe_tower_preview), moving it by hand and keeping arrange away from it (ArrangeJob::prepare_wipe_tower).
// PartPlate's own estimate functions are compiled from upstream (tools/extract_functions.py -> PlateTower.inc).
#pragma once
#include <map>
#include <memory>
#include <set>
#include <vector>

#include "libslic3r/Arrange.hpp"
#include "libslic3r/Color.hpp"
#include "libslic3r/GCode/WipeTowerEstimate.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/ProjectTask.hpp"
#include "libslic3r/TriangleMesh.hpp"

namespace orca {

#include "slic3r/GUI/PlateTower.inc.rel"   // PartPlate.hpp: struct WipeTowerRelocation

// the members of PartPlate that its wipe tower and arrange functions read
struct PlateTower
{
    Slic3r::Model                      *m_model{nullptr};
    Slic3r::DynamicPrintConfig          m_config;         // the plate's own settings
    int                                 m_plate_index{0};
    int                                 m_width{0}, m_depth{0}, m_height{0};
    Slic3r::Pointfs                     m_shape;          // the bed outline and what each nozzle reaches, in the world
    std::vector<Slic3r::Pointfs>        m_extruder_areas;
    Slic3r::BoundingBoxf3               m_bounding_box;   // of the plate, in the world
    Slic3r::Vec3d                       m_origin{Slic3r::Vec3d::Zero()};
    std::vector<Slic3r::FilamentInfo>   slice_filaments_info;
    std::set<std::pair<int, int>>       obj_to_instance_set, outside;

    explicit PlateTower(int plate);
    bool contain_instance_totally(int obj_id, int instance_id) const;
    bool contain_any_instance_totally(int obj_id) const;
    bool valid_instance(int obj_id, int instance_id) const;

    std::vector<int> get_extruders(bool conside_custom_gcode, const Slic3r::DynamicPrintConfig &glb_config, const Slic3r::DynamicPrintConfig &project_config,
                                   bool expand_mixed_slots = true, bool reset_print_wide_ids = false) const;
    Slic3r::WipeTowerFootprint estimate_wipe_tower_footprint(const Slic3r::DynamicPrintConfig &config, int plate_extruder_size = 0,
                                                             bool use_global_objects = false) const;
    Slic3r::arrangement::ArrangePolygon estimate_wipe_tower_polygon(const Slic3r::DynamicPrintConfig &config, int plate_index, Slic3r::Vec3d &wt_pos,
                                                                    Slic3r::Vec3d &wt_size, int plate_extruder_size = 0, bool use_global_objects = false,
                                                                    WipeTowerRelocation *relocation = nullptr) const;
    Slic3r::Polygons wipe_tower_obstacles(const Slic3r::DynamicPrintConfig &config) const;
    // the nozzle each filament of an object prints with
    std::vector<int>         get_filament_maps() const;
    Slic3r::FilamentMapMode  get_filament_map_mode() const;
    std::vector<int>         get_real_filament_maps(const Slic3r::DynamicConfig &g_config, bool *use_global_param = nullptr) const;
    Slic3r::FilamentMapMode  get_real_filament_map_mode(const Slic3r::DynamicConfig &g_config, bool *use_global_param = nullptr) const;
    std::vector<int>         get_effective_exclusion_filament_maps(const Slic3r::DynamicConfig &g_config, const size_t filament_count,
                                                                   const size_t extruder_count) const;
    std::map<int, size_t>    get_object_filament_extruders(const Slic3r::ModelObject &object, const Slic3r::DynamicConfig &g_config,
                                                           const size_t extruder_count) const;
    Slic3r::BoundingBoxf3              get_build_volume(bool use_share = false);
    std::vector<Slic3r::BoundingBoxf3> get_exclude_areas() const;
    const Slic3r::Vec3d               &get_origin() const { return m_origin; }
};

// PartPlate::calc_bounding_boxes: the printer's bed_exclude_area as boxes, four points each, moved by origin
std::vector<Slic3r::BoundingBoxf3> exclude_boxes(const Slic3r::Vec3d &origin);

// one plate's tower as the 3D view draws it (GLWipeTowerVolume): coloured parts in tower coordinates
struct TowerVolume
{
    int                                                     plate{0};
    Slic3r::Transform3d                                     matrix;   // world
    std::vector<std::pair<Slic3r::ColorRGBA, std::shared_ptr<const Slic3r::TriangleMesh>>> parts;
    std::shared_ptr<const Slic3r::TriangleMesh>             shell;    // picking and bounding box
    Slic3r::BoundingBoxf3                                   bbox;     // world
};

// PartPlateList::set_default_wipe_tower_pos_for_plate (core lock held)
void set_default_wipe_tower_pos(int plate, bool init_pos = false);
void set_default_wipe_tower_pos_all();
// the same for settings that are only tried (Slicer::compare): the project keeps its own place for the tower
void place_wipe_tower(Slic3r::DynamicPrintConfig &config, int plate);
// After slicing stopped because the real tower reaches over the edge or into a blocked area: moves it by as much, now that its size is known. False: that is not it, or it fits
// nowhere. `moved`: how much, so that move_wipe_tower can take it back.
bool put_real_tower_on_plate(const Slic3r::Print &print, int plate, Slic3r::Vec2f &moved);
void move_wipe_tower(int plate, const Slic3r::Vec2f &by);
// GLCanvas3D::reload_scene's wipe tower part: clamps the stored positions and builds the volumes (core lock held)
std::vector<TowerVolume> wipe_tower_volumes();
// ArrangeJob::prepare_wipe_tower: fixed items for every unlocked bed; a tower kept low by "No sparse layers" comes with the
// room the toolhead needs beside it, noted in params
void add_wipe_towers_for_arrange(Slic3r::arrangement::ArrangePolygons &unselected, const Slic3r::arrangement::ArrangePolygons &selected, bool only_plate,
                                 int cur_plate, Slic3r::arrangement::ArrangeParams &params);

} // namespace orca
