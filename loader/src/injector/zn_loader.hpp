#pragma once

namespace zn {

// Load every ZN API module library that targets zygote and hand each its
// ZygiskNextAPI vtable (onModuleLoaded). Called once in zygote after the daemon
// connection is up. Loaded ZN modules stay resident for the process lifetime.
void loadAllModules();

}  // namespace zn
