#ifndef AKAR_CSO_H
#define AKAR_CSO_H
#ifdef __cplusplus
extern "C" {
#endif
/* Opaque wrapper over CSOLoader so Akar's C++ never includes CSOLoader's internal headers
 * (it ships its own logging.h / elf_util.h that would collide with Akar's). */
void *akar_cso_load(const char *path);               /* load+link a .so by path; NULL on fail */
void *akar_cso_sym(void *handle, const char *name);  /* resolve a symbol; NULL if absent      */
void  akar_cso_unload(void *handle);                 /* unmap the library and free the handle */
void  akar_cso_abandon(void *handle);                /* free bookkeeping, keep lib mapped     */
#ifdef __cplusplus
}
#endif
#endif
