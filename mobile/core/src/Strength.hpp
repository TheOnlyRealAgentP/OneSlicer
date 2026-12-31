#pragma once
namespace Slic3r { class DynamicPrintConfig; class Model; }

// What the strengths and extras (lookkit/src/easy.rs) need of the engine, see Strength.cpp
namespace orca {
void strength_of_others(Slic3r::DynamicPrintConfig &full);   // the filaments beside the one that is shown
void strength_to_project(Slic3r::Model &model);               // the choice goes into the project's file
void strength_from_project(const Slic3r::Model &model);       // and comes out of it
void strength_saved_as_preset();   // the values are in a print preset of the person now: they are its own, no choice any more
} // namespace orca
