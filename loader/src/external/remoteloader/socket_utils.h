#ifndef RL_SOCKET_UTILS_H
#define RL_SOCKET_UTILS_H
#include <stddef.h>
#include <sys/types.h>
ssize_t read_loop_offset(int fd, void *buf, size_t count, off_t offset);
#endif
