#pragma once

// Replace the loaded module's memfd-backed mappings with anonymous copies holding the
// same bytes. Called after specialization when the anonymous-memory option is on.
void anonymize_module_mappings();
