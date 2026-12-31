///|/ libvgcode is released under the terms of the AGPLv3 or higher
///|/
#ifndef VGCODE_PARALLEL_HPP
#define VGCODE_PARALLEL_HPP

#include <algorithm>
#include <atomic>
#include <cstddef>
#include <exception>
#include <thread>
#include <vector>
#ifdef __EMSCRIPTEN_PTHREADS__
#include <tbb/parallel_for.h>
#endif

namespace libvgcode {

//
// How many threads for_each_part() works with
//
inline size_t threads_count()
{
#if defined(__EMSCRIPTEN__) && !defined(__EMSCRIPTEN_PTHREADS__)
    return 1;
#else
    return std::clamp<size_t>(std::thread::hardware_concurrency(), 1, 8);
#endif
}

//
// Calls f(size_t first, size_t last) for the parts of 0 <= i < count, all of part_size but the last one, on several threads.
// Returns when all are done; throws what the first failing part threw.
//
template<class F>
void for_each_part(size_t count, size_t part_size, F&& f)
{
    const size_t parts = (count + part_size - 1) / part_size;
    std::atomic<size_t> next{ 0 };
    std::vector<std::exception_ptr> errors(std::max<size_t>(std::min(threads_count(), parts), 1));
    auto work = [&](size_t thread) {
        try {
            for (size_t part = next++; part < parts; part = next++)
                f(part * part_size, std::min((part + 1) * part_size, count));
        }
        catch (...) {
            errors[thread] = std::current_exception();
            next = parts;
        }
    };

#ifdef __EMSCRIPTEN_PTHREADS__
    // In a web page the thread that draws is also the one that has to bring new threads to life, so it must not wait for one: that
    // never ends. The threads of TBB are there already, and when they are all busy this one does everything.
    tbb::parallel_for<size_t>(0, errors.size(), work);
#else
    std::vector<std::thread> threads;
    threads.reserve(errors.size() - 1);
    try {
        for (size_t i = 1; i < errors.size(); ++i)
            threads.emplace_back(work, i);
    }
    catch (...) {
        // no more threads to be had: the ones there are do it
    }
    work(0);
    for (std::thread& thread : threads)
        thread.join();
#endif
    for (const std::exception_ptr& error : errors) {
        if (error != nullptr)
            std::rethrow_exception(error);
    }
}

} // namespace libvgcode

#endif // VGCODE_PARALLEL_HPP
