#include <unistd.h>
#include <errno.h>

#include "logging.h"
#include "socket_utils.h"

/* pread/read loop (from BreZygisk socket_utils.c), the only thing remote_csoloader needs
 * from socket_utils. Kept here so the socket code and its deps are not pulled in. */
ssize_t read_loop_offset(int fd, void *buf, size_t count, off_t offset) {
  size_t read_bytes = 0;
  while (read_bytes < count) {
    ssize_t ret;
    if (offset == 0) ret = TEMP_FAILURE_RETRY(read(fd, (char *)buf + read_bytes, count - read_bytes));
    else ret = TEMP_FAILURE_RETRY(pread(fd, (char *)buf + read_bytes, count - read_bytes, offset + read_bytes));
    if (ret == -1) {
      if (errno == EAGAIN) { usleep(1000); continue; }
      PLOGE("read");
      return -1;
    }
    if (ret == 0) return (ssize_t)read_bytes;
    read_bytes += (size_t)ret;
  }
  return (ssize_t)read_bytes;
}
