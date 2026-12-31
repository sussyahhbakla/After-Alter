// A process-wide worker pool. The calling thread always helps with its own job, so nested calls and several
// renders running at once cannot deadlock.
#pragma once
#include <functional>

namespace aa {

/// Number of threads a parallel loop may use, including the caller.
int workerCount();
/// Limit the pool (0 = one per core). Tests use this to check results do not depend on threading.
void setWorkerCount(int n);

/// Runs fn(i) for i in [0, n). Exceptions are rethrown in the caller after every running item has stopped.
void parallelFor(int n, const std::function<void(int)>& fn);

/// Runs fn(y0, y1) over [0, rows) in contiguous bands of at least `minRows`.
void parallelRows(int rows, const std::function<void(int, int)>& fn, int minRows = 16);

}  // namespace aa
