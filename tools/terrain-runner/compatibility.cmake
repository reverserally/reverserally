# Two compiler fixes for the pinned 2022 sources; no model/kernel changes.
# Keep this idempotent so a repeated configure uses the same source tree.
function(rr_replace path before after)
    file(READ "${path}" text)
    string(FIND "${text}" "${before}" old)
    string(FIND "${text}" "${after}" patched)
    if(NOT old EQUAL -1)
        string(REPLACE "${before}" "${after}" text "${text}")
        file(WRITE "${path}" "${text}")
    elseif(patched EQUAL -1)
        message(FATAL_ERROR "Pinned source no longer matches compatibility patch: ${path}")
    endif()
endfunction()
rr_replace("${RR_SOURCE}/src/ncnn/src/cpu.cpp"
    "#if defined(__clang__) || defined(__GNUC__)\n#include <cpuid.h>"
    "#if (defined(__clang__) || defined(__GNUC__)) && !defined(_MSC_VER)\n#include <cpuid.h>")
foreach(ext param bin)
    rr_replace("${RR_SOURCE}/src/main.cpp"
        "L\"%s/%s-x%s.${ext}\", model.c_str(), modelname.c_str(), std::to_string(scale)"
        "L\"%ls/%ls-x%d.${ext}\", model.c_str(), modelname.c_str(), scale")
endforeach()
