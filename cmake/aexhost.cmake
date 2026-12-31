# aexhost.exe: the Windows process that loads .aex plug-ins under Wine. Built with MinGW-w64, no import libraries
# beyond the ones MinGW ships.
find_program(AA_MINGW_CXX NAMES x86_64-w64-mingw32-g++-posix x86_64-w64-mingw32-g++)
file(GLOB AA_HOST_SRC CONFIGURE_DEPENDS ${CMAKE_SOURCE_DIR}/src/plughost/win/*.cpp)
if(NOT AA_MINGW_CXX)
  message(WARNING "MinGW-w64 not found: After Effects plug-ins will not run. Install mingw-w64-gcc.")
elseif(AA_HOST_SRC)
  file(GLOB AA_HOST_HDR CONFIGURE_DEPENDS ${CMAKE_SOURCE_DIR}/src/plughost/*.h ${CMAKE_SOURCE_DIR}/src/plughost/win/*.h)
  set(AA_HOST_EXE ${CMAKE_BINARY_DIR}/aexhost.exe)
  add_custom_command(
    OUTPUT ${AA_HOST_EXE}
    COMMAND ${AA_MINGW_CXX} -std=c++20 -O2 -Wall -Wextra -Wno-unused-parameter -Wno-cast-function-type
            -static -s -I${CMAKE_SOURCE_DIR}/src -o ${AA_HOST_EXE} ${AA_HOST_SRC} -lole32 -luuid -lgdi32 -luser32 -lversion
    DEPENDS ${AA_HOST_SRC} ${AA_HOST_HDR}
    COMMENT "Building aexhost.exe" VERBATIM)
  add_custom_target(aexhost ALL DEPENDS ${AA_HOST_EXE})
  install(FILES ${AA_HOST_EXE} DESTINATION lib/after-alter)
endif()
