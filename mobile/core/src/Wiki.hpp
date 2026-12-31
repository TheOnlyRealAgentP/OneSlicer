#pragma once
#include <string>

// Addresses in the program's wiki (../../wiki): a page and the place on it, "calibration-tests#temperature", or "" for its first page.
// "settings#KEY" is the entry of that setting. A test of the wiki (wiki/build/tests/wiki.rs) reads these calls in the source, here, in the
// app and in the web page, and fails when a page or place does not exist.
namespace orca {
std::string wiki_page(const std::string &page);
// a link of OrcaSlicer's texts into its own wiki: the fitting place in ours, or "" when there is none; other links stay
std::string wiki_instead_of(const std::string &link);
}
