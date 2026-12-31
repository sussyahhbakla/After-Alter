# QuickJS-NG (MIT), used to run expressions. Local changes are listed in third_party/README.md.
add_library(aa_quickjs STATIC quickjs/quickjs.c quickjs/libregexp.c quickjs/libunicode.c quickjs/dtoa.c)
target_include_directories(aa_quickjs PUBLIC quickjs)
target_compile_definitions(aa_quickjs PRIVATE _GNU_SOURCE)
target_compile_options(aa_quickjs PRIVATE -w -funsigned-char)
target_link_libraries(aa_quickjs PUBLIC m Threads::Threads)

# doctest (MIT), tests only.
add_library(aa_doctest INTERFACE)
target_include_directories(aa_doctest INTERFACE doctest)

# Clipper2 (Boost), boolean operations on polygons: merge paths and offset paths.
add_library(aa_clipper2 STATIC clipper2/src/clipper.engine.cpp)
target_include_directories(aa_clipper2 PUBLIC clipper2/include)
# Points carry a tag that says which curve they came from.
target_compile_definitions(aa_clipper2 PUBLIC USINGZ)
target_compile_options(aa_clipper2 PRIVATE -w)
