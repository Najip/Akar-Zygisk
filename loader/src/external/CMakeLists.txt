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

# Remote CSOLoader (GPL-3.0, from BreZygisk/ReZygisk): maps libzygisk.so into zygote by hand
# (remote ELF loading via ptrace), so the loader never gets a linker soinfo. Built isolated;
# localize.sh renames every global except rl_inject_loader so its helpers never collide with
# the ptracer's own symbols (e.g. remote_call, find_module_return_addr).
# -fno-lto is required: the release config builds with -flto, which makes every .o LLVM bitcode,
# and objcopy --redefine-syms (in localize.sh below) cannot rewrite bitcode -- only real ELF.
# This tiny lib loses nothing meaningful by opting out of LTO.
file(GLOB REMOTELOADER_SRC remoteloader/*.c)
add_library(remoteloader STATIC ${REMOTELOADER_SRC})
set_target_properties(remoteloader PROPERTIES C_STANDARD 11)
target_include_directories(remoteloader PRIVATE remoteloader)
target_include_directories(remoteloader INTERFACE remoteloader)
target_compile_definitions(remoteloader PRIVATE _GNU_SOURCE)
target_compile_options(remoteloader PRIVATE -fno-lto -Wno-int-conversion -Wno-unused-parameter -Wno-sign-compare -Wno-unused-variable -Wno-unused-function)
target_link_libraries(remoteloader log)
add_custom_command(TARGET remoteloader POST_BUILD
    COMMAND sh ${CMAKE_CURRENT_SOURCE_DIR}/remoteloader/localize.sh ${CMAKE_NM} ${CMAKE_OBJCOPY} ${CMAKE_RANLIB} $<TARGET_FILE:remoteloader>
    VERBATIM)
