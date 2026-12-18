project(external)

OPTION(LSPLT_BUILD_SHARED OFF)
add_subdirectory(lsplt/lsplt/src/main/jni)

add_library(phmap INTERFACE)
target_include_directories(phmap INTERFACE parallel-hashmap)
target_compile_options(phmap INTERFACE -Wno-unused-value)

# CSOLoader (GPL-3.0, ThePedroo/PerformanC): a traceless custom ELF loader used to load
# Zygisk modules without the system linker, so they never appear in the linker's solist.
# Built as its own static lib with its internal headers PRIVATE; only wrap/akar_cso.h is
# exposed, so its logging.h / elf_util.h never collide with the injector's own headers.
file(GLOB CSOLOADER_SRC csoloader/src/*.c csoloader/wrap/cso_wrap.c)
add_library(csoloader STATIC ${CSOLOADER_SRC})
set_target_properties(csoloader PROPERTIES C_STANDARD 99)
target_include_directories(csoloader PRIVATE csoloader/include)
target_include_directories(csoloader PUBLIC csoloader/wrap)
target_compile_options(csoloader PRIVATE -Wno-int-conversion -Wno-unused-parameter -Wno-sign-compare -Wno-unused-variable)
target_link_libraries(csoloader log)
