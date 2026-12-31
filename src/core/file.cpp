#include "core/file.h"

#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

#include <cerrno>
#include <cstring>
#include <stdexcept>

namespace aa {
namespace {
[[noreturn]] void raise(const std::string& what, const std::string& path) {
  throw std::runtime_error(what + " " + path + ": " + std::strerror(errno));
}
template <class C> C slurp(const std::string& path) {
  int fd = ::open(path.c_str(), O_RDONLY | O_CLOEXEC);
  if (fd < 0) raise("Cannot open", path);
  struct stat st{};
  if (::fstat(fd, &st) != 0 || S_ISDIR(st.st_mode)) {
    if (S_ISDIR(st.st_mode)) errno = EISDIR;
    int e = errno;
    ::close(fd);
    errno = e;
    raise("Cannot read", path);
  }
  C out;
  out.resize(size_t(st.st_size));
  size_t got = 0;
  while (true) {
    if (got == out.size()) out.resize(out.size() + 65536);
    ssize_t n = ::read(fd, out.data() + got, out.size() - got);
    if (n < 0 && errno == EINTR) continue;
    if (n < 0) { int e = errno; ::close(fd); errno = e; raise("Cannot read", path); }
    if (n == 0) break;
    got += size_t(n);
  }
  ::close(fd);
  out.resize(got);
  return out;
}
}  // namespace

std::vector<uint8_t> readFile(const std::string& path) { return slurp<std::vector<uint8_t>>(path); }
std::string readTextFile(const std::string& path) { return slurp<std::string>(path); }

void writeFile(const std::string& path, const void* data, size_t size) {
  std::string tmp = path + ".tmp" + std::to_string(::getpid());
  int fd = ::open(tmp.c_str(), O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0644);
  if (fd < 0) raise("Cannot write", path);
  auto* p = static_cast<const char*>(data);
  auto giveUp = [&] { int e = errno; ::close(fd); ::unlink(tmp.c_str()); errno = e; raise("Cannot write", path); };
  while (size > 0) {
    ssize_t n = ::write(fd, p, size);
    if (n < 0 && errno == EINTR) continue;
    if (n <= 0) giveUp();
    p += n;
    size -= size_t(n);
  }
  if (::fsync(fd) != 0 && errno != EINVAL && errno != EROFS) giveUp();
  ::close(fd);
  if (::rename(tmp.c_str(), path.c_str()) != 0) { int e = errno; ::unlink(tmp.c_str()); errno = e; raise("Cannot write", path); }
}

}  // namespace aa
