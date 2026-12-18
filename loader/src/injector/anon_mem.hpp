#pragma once

// Replace the loaded module's memfd-backed mappings with anonymous copies holding the
// same bytes. Called after specialization when the anonymous-memory option is on.
// Record a just-loaded module's address range so anonymize_module_mappings only touches
// that module's own memory, never ART's identically-named jit-cache. Call once per module.
void register_module_range(void *module_entry);

void anonymize_module_mappings();
