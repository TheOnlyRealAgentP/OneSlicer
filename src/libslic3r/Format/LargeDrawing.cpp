#include "LargeDrawing.hpp"
#include "../I18N.hpp"
#include "clipper2/clipper.h"

namespace Slic3r::LargeDrawing {

// Clipper goes from height to height and passes along all lines it crosses there, one after the other through a list, and again for every place where an
// outline begins. An embossed shape goes through it about eight times.
// Measured on a desktop processor, waves side by side in one outline (steps, all of the shape):
//   1,000 waves: 2 million, 0.9 s    2,000: 8 million, 4.3 s    4,000: 32 million, 17 s    7,000: 98 million, 63 s    50,000: 5,000 million
// Ordinary drawings are far away from that: a map with a coast of 24,000 lines has 0.5 million (0.26 s), lace with 4,061 holes 10 million (1.2 s, most of
// its steps are cheap ones). With 20 million a shape takes ten seconds, a tablet about three times as long; people can stop it at any time.
static const double MOST_SWEEP_STEPS = 20e6;

Help &help()
{
    static Help h;
    return h;
}

void clipper_asks(bool (*keep_going)())
{
    Clipper2Lib::keep_going = keep_going;
}

static void refuse()
{
    throw Refused(_u8L("This drawing has too many fine lines close together to work with here. Try a simpler drawing."));
}

void check_sweep(const Polygons &closed, const Polylines &open)
{
    if (help().sweep && help().sweep(closed, open).y() > MOST_SWEEP_STEPS)
        refuse();
}

bool turn_for_sweep(const Polyline &open)
{
    if (!help().sweep)
        return false;
    const Vec2d steps = help().sweep({}, {open});
    if (steps.y() <= MOST_SWEEP_STEPS)
        return false;
    if (steps.x() > MOST_SWEEP_STEPS)
        refuse();
    return true;
}

} // namespace Slic3r::LargeDrawing
