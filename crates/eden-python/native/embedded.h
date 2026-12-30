// OURS: the DLL embeds its Python modules in the program. Here each one is
// noted under its name, and `host.cpp` offers them all from one file.
#pragma once

#include <pybind11/embed.h>

bool EdenModule(const char* name, void (*fill)(pybind11::module_&));

#undef PYBIND11_EMBEDDED_MODULE
#define PYBIND11_EMBEDDED_MODULE(name, variable, ...)                          \
    static void EdenFill_##name(pybind11::module_&);                           \
    static const bool eden_has_##name = EdenModule(#name, &EdenFill_##name);   \
    static void EdenFill_##name([[maybe_unused]] pybind11::module_& variable)
