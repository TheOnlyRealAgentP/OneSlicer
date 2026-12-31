#include "SupportChoices.hpp"

#include "../../toolpaths/include/toolpaths.h"
#include "../ClipperUtils.hpp"
#include "../Config.hpp"
#include "../ExPolygon.hpp"
#include "../Layer.hpp"
#include "../Model.hpp"
#include "../Print.hpp"
#include "../PrintConfig.hpp"
#include "../Surface.hpp"
#include "../libslic3r.h"

#include <algorithm>
#include <cstddef>
#include <utility>

namespace Slic3r::SupportChoices {

static bool asks(const ConfigBase &config)
{
    const auto *kind = config.option<ConfigOptionEnum<SupportKind>>("support_kind");
    return kind != nullptr && kind->value != SupportKind::Object;
}

void apply(PrintObjectConfig &config, const ModelObject &object)
{
    bool mixed = asks(object.config.get());
    for (const ModelVolume *volume : object.volumes)
        mixed |= (volume->is_model_part() || volume->is_modifier()) && asks(volume->config.get());
    for (const auto &range : object.layer_config_ranges)
        mixed |= asks(range.second.get());
    if (mixed && config.enable_support.value) {
        const SupportType type = config.support_type.value;
        config.support_type.value  = is_auto(type) ? stTreeAuto : stTree;
        config.support_style.value = smsTreeHybrid;
    }
    if (config.support_thin_tips.value && is_tree(config.support_type.value)) {
        config.support_interface_top_layers.value = 0;
        config.tree_support_tip_diameter.value    = config.support_thin_tip_diameter.value;
    }
}

coordf_t thin_tip_radius(const PrintObjectConfig &config, coordf_t line, coordf_t below, coordf_t branch, coordf_t growth)
{
    return ::thin_tip_radius(below, branch, 0.5 * std::max(config.support_thin_tip_diameter.value, line), config.support_thin_tip_length.value, growth);
}

Kinds::Kinds(const PrintObject &object)
{
    for (size_t i = 0; i < object.num_printing_regions(); ++ i)
        m_mixed |= asks(object.printing_region(i).config());
    if (! m_mixed)
        return;
    // The config of the object says hybrid trees already (apply). What was chosen is with the model or holds for all objects.
    const PrintObjectConfig  &all   = object.print()->default_object_config();
    const DynamicPrintConfig &own   = object.model_object()->config.get();
    const auto               *type  = own.option<ConfigOptionEnum<SupportType>>("support_type");
    const auto               *style = own.option<ConfigOptionEnum<SupportMaterialStyle>>("support_style");
    m_normal = ! is_tree(type ? type->value : all.support_type.value);
    m_hybrid = ! m_normal && (style ? style->value : all.support_style.value) == smsTreeHybrid;
}

// Where on this layer that kind is asked for, a little wider than the part, as overhangs may reach over it.
static ExPolygons area_of(const Layer &layer, SupportKind kind)
{
    ExPolygons out;
    for (const LayerRegion *region : layer.regions())
        if (region->region().config().support_kind.value == kind)
            append(out, to_expolygons(region->slices.surfaces));
    return out.empty() ? out : offset_ex(union_ex(out), float(scale_(0.4)));
}

void Kinds::split(const Layer &layer, const ExPolygon &overhang, double big, ExPolygons &branches, ExPolygons &normal) const
{
    normal   = intersection_ex(ExPolygons{ overhang }, area_of(layer, SupportKind::Normal));
    branches = intersection_ex(ExPolygons{ overhang }, area_of(layer, SupportKind::Tree));
    for (ExPolygon &rest : diff_ex(diff_ex(ExPolygons{ overhang }, normal), branches))
        (m_normal || (m_hybrid && rest.area() > big) ? normal : branches).emplace_back(std::move(rest));
}

} // namespace Slic3r::SupportChoices
