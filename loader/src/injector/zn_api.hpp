#pragma once

#include "zygisk_next_api.h"
#include <string>

// ZN (Zygisk Next) API runtime for AkarZygisk. Adapted from NyaZygisk / Zygisk Next
// Next (GPL-3.0); AkarZygisk's zygisk_next_api.h is identical to that upstream.
//
// Z1 scope: a ZN module's libraries that target zygote are loaded into zygote and
// handed a ZygiskNextAPI vtable. The vtable backs pltHook with lsplt and the symbol
// resolver with elf_util. inlineHook, connectCompanion and getRuntime are stubbed
// until their milestones (inline-hook engine, companion protocol, HYOS runtime).

namespace zn {

// Per-loaded-module handle passed back as the module's self_handle.
struct ZnModuleHandle {
    std::string name;
    bool companion = false;
    int target_api_version = 0;
};

// Pick the vtable for a module's declared target_api_version.
const ZygiskNextAPI* getApiForVersion(int target_api_version);

}  // namespace zn
