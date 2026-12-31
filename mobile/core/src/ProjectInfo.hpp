// What a project says about itself (name, author, license, description) and what lies beside its models (pictures, parts lists, guides)
#pragma once

namespace Slic3r { class Model; }

namespace orca {

// a new project has none of it
void project_info_clear(Slic3r::Model &model);
// what was read from a file goes to the open project. "whole": the file was opened as a project, so it takes the place of what was there;
// otherwise only its models were taken, and it is added when the open project says nothing yet
void project_info_take(Slic3r::Model &from, Slic3r::Model &to, bool whole);

} // namespace orca
