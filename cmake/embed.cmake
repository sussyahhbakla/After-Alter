# aa_embed_data(<target> <dir>)
# Compiles every file below <dir> into the target; src/core/resources.h reads them back by relative path.
function(aa_embed_data target dir)
  file(GLOB_RECURSE files CONFIGURE_DEPENDS RELATIVE "${dir}" "${dir}/*")
  set(asm "    .section .rodata\n")
  set(decl "")
  set(rows "")
  set(deps "")
  set(n 0)
  foreach(f IN LISTS files)
    string(APPEND asm "    .balign 16\n    .global aa_res_${n}\naa_res_${n}:\n    .incbin \"${dir}/${f}\"\n    .global aa_res_${n}_end\naa_res_${n}_end:\n    .byte 0\n")
    string(APPEND decl "extern const char aa_res_${n}[], aa_res_${n}_end[];\n")
    string(APPEND rows "  {\"${f}\", aa_res_${n}, aa_res_${n}_end},\n")
    list(APPEND deps "${dir}/${f}")
    math(EXPR n "${n} + 1")
  endforeach()
  string(APPEND asm "    .section .note.GNU-stack,\"\",%progbits\n")
  file(GENERATE OUTPUT "${CMAKE_BINARY_DIR}/embed/resources.S" CONTENT "${asm}")
  file(GENERATE OUTPUT "${CMAKE_BINARY_DIR}/embed/resources.cpp" CONTENT
"#include \"core/resources.h\"
extern \"C\" {
${decl}}
namespace {
struct Row { std::string_view name; const char *begin, *end; };
const Row rows[] = {
${rows}  {{}, nullptr, nullptr}};
}
namespace aa {
std::string_view resource(std::string_view name) {
  for (auto& r : rows)
    if (r.begin && r.name == name) return {r.begin, size_t(r.end - r.begin)};
  return {};
}
std::vector<std::string_view> resourceNames(std::string_view prefix) {
  std::vector<std::string_view> out;
  for (auto& r : rows)
    if (r.begin && r.name.substr(0, prefix.size()) == prefix) out.push_back(r.name);
  return out;
}
}
")
  set_source_files_properties("${CMAKE_BINARY_DIR}/embed/resources.S" PROPERTIES GENERATED TRUE OBJECT_DEPENDS "${deps}")
  set_source_files_properties("${CMAKE_BINARY_DIR}/embed/resources.cpp" PROPERTIES GENERATED TRUE)
  target_sources(${target} PRIVATE "${CMAKE_BINARY_DIR}/embed/resources.S" "${CMAKE_BINARY_DIR}/embed/resources.cpp")
endfunction()
