#include "core/parallel.h"

#include <algorithm>
#include <atomic>
#include <condition_variable>
#include <deque>
#include <exception>
#include <memory>
#include <mutex>
#include <thread>
#include <vector>

namespace aa {
namespace {

struct Job {
  const std::function<void(int)>* fn = nullptr;
  int count = 0;
  std::atomic<int> next{0};
  std::atomic<int> finished{0};
  std::atomic<bool> failed{false};
  std::exception_ptr error;
  std::mutex m;
  std::condition_variable cv;

  /// Takes items until none are left. Returns false if there was nothing to take.
  bool run() {
    bool any = false;
    for (;;) {
      int i = next.fetch_add(1, std::memory_order_relaxed);
      if (i >= count) return any;
      any = true;
      if (!failed.load(std::memory_order_relaxed)) {
        try {
          (*fn)(i);
        } catch (...) {
          std::lock_guard lock(m);
          if (!failed.exchange(true)) error = std::current_exception();
        }
      }
      if (finished.fetch_add(1, std::memory_order_acq_rel) + 1 == count) {
        std::lock_guard lock(m);
        cv.notify_all();
      }
    }
  }
};

class Pool {
 public:
  Pool() { start(0); }
  ~Pool() { stop(); }

  int size() const { return int(threads_.size()) + 1; }

  void start(int n) {
    if (n <= 0) n = std::max(1, int(std::thread::hardware_concurrency()));
    quit_ = false;
    for (int i = 1; i < n; ++i) threads_.emplace_back([this] { loop(); });
  }
  void stop() {
    {
      std::lock_guard lock(m_);
      quit_ = true;
    }
    cv_.notify_all();
    for (auto& t : threads_) t.join();
    threads_.clear();
  }

  void run(int n, const std::function<void(int)>& fn) {
    auto job = std::make_shared<Job>();
    job->fn = &fn;
    job->count = n;
    {
      std::lock_guard lock(m_);
      jobs_.push_back(job);
    }
    if (n > 2) cv_.notify_all(); else cv_.notify_one();
    job->run();
    {
      std::unique_lock lock(job->m);
      job->cv.wait(lock, [&] { return job->finished.load(std::memory_order_acquire) == n; });
    }
    {
      std::lock_guard lock(m_);
      if (auto it = std::find(jobs_.begin(), jobs_.end(), job); it != jobs_.end()) jobs_.erase(it);
    }
    if (job->error) std::rethrow_exception(job->error);
  }

 private:
  void loop() {
    for (;;) {
      std::shared_ptr<Job> job;
      {
        std::unique_lock lock(m_);
        cv_.wait(lock, [&] { return quit_ || !jobs_.empty(); });
        if (quit_) return;
        job = jobs_.front();
        // A fully claimed job has no work to offer; drop it so waiting threads can sleep.
        if (job->next.load(std::memory_order_relaxed) >= job->count) {
          jobs_.pop_front();
          continue;
        }
      }
      job->run();
    }
  }

  std::vector<std::thread> threads_;
  std::deque<std::shared_ptr<Job>> jobs_;
  std::mutex m_;
  std::condition_variable cv_;
  bool quit_ = false;
};

Pool& pool() {
  static Pool p;
  return p;
}

}  // namespace

int workerCount() { return pool().size(); }

void setWorkerCount(int n) {
  pool().stop();
  pool().start(n);
}

void parallelFor(int n, const std::function<void(int)>& fn) {
  if (n <= 0) return;
  if (n == 1 || pool().size() == 1) {
    for (int i = 0; i < n; ++i) fn(i);
    return;
  }
  pool().run(n, fn);
}

void parallelRows(int rows, const std::function<void(int, int)>& fn, int minRows) {
  if (rows <= 0) return;
  // More bands than threads keeps cores busy when some rows cost more than others.
  int bands = std::min(pool().size() * 4, std::max(1, rows / std::max(1, minRows)));
  if (bands <= 1) {
    fn(0, rows);
    return;
  }
  parallelFor(bands, [&](int i) {
    int y0 = int(int64_t(rows) * i / bands), y1 = int(int64_t(rows) * (i + 1) / bands);
    if (y1 > y0) fn(y0, y1);
  });
}

}  // namespace aa
