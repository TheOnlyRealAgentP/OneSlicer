#pragma once
#include <string>

namespace orca {
void web_emit(const std::string &kind, const std::string &data);   // to the page, from any thread
void web_answer(const std::string &answer);                       // the page's answer to a question of Host::ask
#ifndef __EMSCRIPTEN__
extern void (*web_on_event)(const std::string &, const std::string &);   // the same engine as a command line program
#endif
} // namespace orca
