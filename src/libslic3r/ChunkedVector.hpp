#ifndef slic3r_ChunkedVector_hpp_
#define slic3r_ChunkedVector_hpp_

#include <algorithm>
#include <cassert>
#include <cstddef>
#include <iterator>
#include <type_traits>
#include <utility>
#include <vector>

namespace Slic3r {

// A list for millions of elements which grows block by block. Unlike a std::vector it never holds an old and a new
// copy of itself while it grows, nor up to twice the room it needs, and adding an element leaves references to the
// others valid. Reading by index takes one step more.
template<class T, size_t BlockSize = 2048> class ChunkedVector
{
    static_assert(BlockSize > 0 && (BlockSize & (BlockSize - 1)) == 0, "the size of a block has to be a power of two");

    template<bool Const> class Iterator
    {
        using Container = std::conditional_t<Const, const ChunkedVector, ChunkedVector>;
        Container *m_container{ nullptr };
        size_t     m_index{ 0 };
        friend class ChunkedVector;
        friend class Iterator<true>;

    public:
        using iterator_category = std::random_access_iterator_tag;
        using value_type        = T;
        using difference_type   = std::ptrdiff_t;
        using reference         = std::conditional_t<Const, const T&, T&>;
        using pointer           = std::conditional_t<Const, const T*, T*>;

        Iterator() = default;
        Iterator(Container *container, size_t index) : m_container(container), m_index(index) {}
        template<bool Other, class = std::enable_if_t<Const && !Other>>
        Iterator(const Iterator<Other> &other) : m_container(other.m_container), m_index(other.m_index) {}

        reference operator*() const { return (*m_container)[m_index]; }
        pointer   operator->() const { return &(*m_container)[m_index]; }
        reference operator[](difference_type n) const { return (*m_container)[m_index + n]; }

        Iterator &operator++() { ++m_index; return *this; }
        Iterator &operator--() { --m_index; return *this; }
        Iterator  operator++(int) { Iterator ret = *this; ++m_index; return ret; }
        Iterator  operator--(int) { Iterator ret = *this; --m_index; return ret; }
        Iterator &operator+=(difference_type n) { m_index += n; return *this; }
        Iterator &operator-=(difference_type n) { m_index -= n; return *this; }
        friend Iterator operator+(Iterator it, difference_type n) { return it += n; }
        friend Iterator operator+(difference_type n, Iterator it) { return it += n; }
        friend Iterator operator-(Iterator it, difference_type n) { return it -= n; }
        friend difference_type operator-(const Iterator &a, const Iterator &b) { return difference_type(a.m_index) - difference_type(b.m_index); }
        friend bool operator==(const Iterator &a, const Iterator &b) { return a.m_index == b.m_index; }
        friend bool operator!=(const Iterator &a, const Iterator &b) { return a.m_index != b.m_index; }
        friend bool operator<(const Iterator &a, const Iterator &b) { return a.m_index < b.m_index; }
        friend bool operator>(const Iterator &a, const Iterator &b) { return a.m_index > b.m_index; }
        friend bool operator<=(const Iterator &a, const Iterator &b) { return a.m_index <= b.m_index; }
        friend bool operator>=(const Iterator &a, const Iterator &b) { return a.m_index >= b.m_index; }
    };

public:
    using value_type      = T;
    using size_type       = size_t;
    using difference_type = std::ptrdiff_t;
    using reference       = T&;
    using const_reference = const T&;
    using iterator        = Iterator<false>;
    using const_iterator  = Iterator<true>;

    ChunkedVector() = default;
    ChunkedVector(const ChunkedVector &other) { for (const T &value : other) push_back(value); }
    ChunkedVector(ChunkedVector &&other) noexcept : m_blocks(std::move(other.m_blocks)), m_size(std::exchange(other.m_size, 0)) { other.m_blocks.clear(); }
    ChunkedVector &operator=(ChunkedVector other) noexcept { swap(other); return *this; }

    void swap(ChunkedVector &other) noexcept { m_blocks.swap(other.m_blocks); std::swap(m_size, other.m_size); }

    size_t size() const { return m_size; }
    bool   empty() const { return m_size == 0; }

    T       &operator[](size_t i) { assert(i < m_size); return m_blocks[i / BlockSize][i % BlockSize]; }
    const T &operator[](size_t i) const { assert(i < m_size); return m_blocks[i / BlockSize][i % BlockSize]; }
    T       &front() { return (*this)[0]; }
    const T &front() const { return (*this)[0]; }
    T       &back() { return (*this)[m_size - 1]; }
    const T &back() const { return (*this)[m_size - 1]; }

    iterator       begin() { return { this, 0 }; }
    iterator       end() { return { this, m_size }; }
    const_iterator begin() const { return { this, 0 }; }
    const_iterator end() const { return { this, m_size }; }

    void push_back(const T &value) { emplace_back(value); }
    void push_back(T &&value) { emplace_back(std::move(value)); }
    template<class... Args> T &emplace_back(Args &&...args)
    {
        if (m_size == m_blocks.size() * BlockSize) {
            std::vector<T> block;
            block.reserve(BlockSize);
            // Built before the block is added, for the case that an argument is an element of this list
            block.emplace_back(std::forward<Args>(args)...);
            m_blocks.emplace_back(std::move(block));
        } else
            m_blocks.back().emplace_back(std::forward<Args>(args)...);
        ++m_size;
        return m_blocks.back().back();
    }
    void pop_back()
    {
        assert(m_size > 0);
        m_blocks.back().pop_back();
        if (m_blocks.back().empty())
            m_blocks.pop_back();
        --m_size;
    }
    // New elements are value initialized.
    void resize(size_t size)
    {
        while (m_size > size)
            pop_back();
        while (m_size < size)
            emplace_back();
    }
    iterator erase(const_iterator position)
    {
        assert(position.m_index < m_size);
        for (size_t i = position.m_index + 1; i < m_size; ++i)
            (*this)[i - 1] = std::move((*this)[i]);
        pop_back();
        return { this, position.m_index };
    }
    // Gives the memory back too.
    void clear() { ChunkedVector().swap(*this); }

    // Frees the memory of elements before index i, as far as whole blocks lie before it. They must not be used any more,
    // the others keep their index. Afterwards the list may only be read from there on, or cleared.
    void release_before(size_t i)
    {
        for (size_t block = std::min(i, m_size) / BlockSize; block > 0 && !m_blocks[block - 1].empty(); --block)
            std::vector<T>().swap(m_blocks[block - 1]);
    }

    size_t memsize() const { return m_blocks.capacity() * sizeof(std::vector<T>) + m_blocks.size() * BlockSize * sizeof(T); }

private:
    std::vector<std::vector<T>> m_blocks;
    size_t                      m_size{ 0 };
};

} // namespace Slic3r

#endif // slic3r_ChunkedVector_hpp_
