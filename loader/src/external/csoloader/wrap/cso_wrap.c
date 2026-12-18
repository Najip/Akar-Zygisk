#include <stdlib.h>
#include <csoloader.h>
#include "akar_cso.h"

void *akar_cso_load(const char *path) {
    struct csoloader *lib = (struct csoloader *) calloc(1, sizeof(struct csoloader));
    if (!lib) return NULL;
    if (!csoloader_load(lib, path)) { free(lib); return NULL; }
    return lib;
}
void *akar_cso_sym(void *handle, const char *name) {
    if (!handle) return NULL;
    return csoloader_get_symbol((struct csoloader *) handle, name);
}
void akar_cso_unload(void *handle) {
    if (!handle) return;
    csoloader_unload((struct csoloader *) handle);
    free(handle);
}
void akar_cso_abandon(void *handle) {
    if (!handle) return;
    csoloader_abandon((struct csoloader *) handle);
    free(handle);
}
