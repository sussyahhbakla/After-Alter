cmake_minimum_required(VERSION 3.22)
project(AfterAlter VERSION 0.1.0 LANGUAGES C CXX ASM)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release CACHE STRING "" FORCE)
endif()

option(AA_GUI "Build the desktop app (needs Qt 6)" ON)
option(AA_TESTS "Build the test program" ON)
option(AA_NATIVE "Optimise for the CPU of the machine doing the build" OFF)
option(AA_PLUGIN_HOST "Build aexhost.exe, the Windows-side plugin host (needs MinGW-w64)" ON)

find_program(CCACHE_PROGRAM ccache)
if(CCACHE_PROGRAM AND NOT CMAKE_CXX_COMPILER_LAUNCHER)
  set(CMAKE_C_COMPILER_LAUNCHER ${CCACHE_PROGRAM})
  set(CMAKE_CXX_COMPILER_LAUNCHER ${CCACHE_PROGRAM})
endif()

add_compile_options($<$<COMPILE_LANGUAGE:C,CXX>:-Wall>)
add_compile_options($<$<COMPILE_LANGUAGE:CXX>:-Wextra> $<$<COMPILE_LANGUAGE:CXX>:-Wno-unused-parameter>
                    $<$<COMPILE_LANGUAGE:CXX>:-Wno-missing-field-initializers>)
# Vectorise float loops without giving up NaN/Inf semantics.
add_compile_options($<$<COMPILE_LANGUAGE:C,CXX>:-fno-math-errno> $<$<COMPILE_LANGUAGE:C,CXX>:-fno-trapping-math>)
if(AA_NATIVE)
  add_compile_options($<$<COMPILE_LANGUAGE:C,CXX>:-march=native>)
elseif(CMAKE_SYSTEM_PROCESSOR MATCHES "x86_64|AMD64")
  add_compile_options($<$<COMPILE_LANGUAGE:C,CXX>:-march=x86-64-v2>)
endif()
set(CMAKE_CXX_FLAGS_RELEASE "-O2 -ftree-vectorize -DNDEBUG")
set(CMAKE_C_FLAGS_RELEASE "-O2 -DNDEBUG")

find_package(PkgConfig REQUIRED)
find_package(Threads REQUIRED)
find_package(ZLIB REQUIRED)
pkg_check_modules(FFMPEG REQUIRED IMPORTED_TARGET libavformat libavcodec libavutil libswscale libswresample)
pkg_check_modules(TEXTLIBS REQUIRED IMPORTED_TARGET freetype2 harfbuzz fontconfig)

include(cmake/embed.cmake)

# --- third party -------------------------------------------------------------
add_subdirectory(third_party)

# --- engine: everything except the UI ----------------------------------------
# An OBJECT library, not a static one: effects register themselves from static
# initialisers, and a static library would silently drop files nothing refers to.
file(GLOB_RECURSE AA_ENGINE_SRC CONFIGURE_DEPENDS
  src/core/*.cpp src/model/*.cpp src/aep/*.cpp src/expr/*.cpp src/render/*.cpp
  src/text/*.cpp src/shape/*.cpp src/media/*.cpp src/fx/*.cpp src/plughost/*.cpp)
list(FILTER AA_ENGINE_SRC EXCLUDE REGEX "/plughost/win/")
add_library(aa_engine OBJECT ${AA_ENGINE_SRC})
target_include_directories(aa_engine PUBLIC src)
target_link_libraries(aa_engine PUBLIC Threads::Threads ZLIB::ZLIB PkgConfig::FFMPEG PkgConfig::TEXTLIBS aa_quickjs aa_clipper2)
target_compile_definitions(aa_engine PUBLIC AA_VERSION="${PROJECT_VERSION}")
aa_embed_data(aa_engine ${CMAKE_SOURCE_DIR}/data)
# The keyframe fit depends on exact rounding; fused multiply-add would change it.
set_source_files_properties(src/model/interpolate.cpp PROPERTIES COMPILE_OPTIONS "-ffp-contract=off")

add_library(aa INTERFACE)
target_link_libraries(aa INTERFACE aa_engine $<TARGET_OBJECTS:aa_engine>)
target_include_directories(aa INTERFACE src)

# --- command line renderer ----------------------------------------------------
file(GLOB AA_CLI_SRC CONFIGURE_DEPENDS src/cli/*.cpp)
add_executable(aalter ${AA_CLI_SRC})
target_link_libraries(aalter PRIVATE aa)
install(TARGETS aalter RUNTIME DESTINATION bin)

# --- Windows plugin host ------------------------------------------------------
if(AA_PLUGIN_HOST)
  include(cmake/aexhost.cmake)
endif()

# --- desktop app --------------------------------------------------------------
if(AA_GUI)
  add_subdirectory(src/app)
endif()

# --- tests --------------------------------------------------------------------
if(AA_TESTS)
  enable_testing()
  file(GLOB AA_TEST_SRC CONFIGURE_DEPENDS tests/*.cpp)
  add_executable(aa_tests ${AA_TEST_SRC})
  target_link_libraries(aa_tests PRIVATE aa aa_doctest)
  target_compile_definitions(aa_tests PRIVATE AA_SOURCE_DIR="${CMAKE_SOURCE_DIR}")
  add_test(NAME unit COMMAND aa_tests)
endif()
