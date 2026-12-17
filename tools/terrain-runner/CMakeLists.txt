cmake_minimum_required(VERSION 3.31...3.31)

# A native build on each OS, using the same compiler, model and source revisions.
# Run Windows builds in an x64 Visual Studio developer shell (SDK/C++ headers).
set(LLVM_ROOT "" CACHE PATH "LLVM 21.1.8 installation including libomp")
if(NOT LLVM_ROOT)
    message(FATAL_ERROR "Set LLVM_ROOT to an LLVM 21.1.8 installation including libomp")
endif()
if(CMAKE_HOST_WIN32)
    set(RR_EXE_SUFFIX .exe)
endif()
set(CMAKE_C_COMPILER "${LLVM_ROOT}/bin/clang${RR_EXE_SUFFIX}" CACHE FILEPATH "" FORCE)
set(CMAKE_CXX_COMPILER "${LLVM_ROOT}/bin/clang++${RR_EXE_SUFFIX}" CACHE FILEPATH "" FORCE)
set(CMAKE_POLICY_DEFAULT_CMP0091 NEW)
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
project(reverserally_terrain_runner LANGUAGES C CXX)
if(NOT CMAKE_CXX_COMPILER_ID STREQUAL "Clang" OR
   NOT CMAKE_CXX_COMPILER_VERSION VERSION_EQUAL "21.1.8")
    message(FATAL_ERROR "The terrain runner is pinned to upstream Clang 21.1.8")
endif()
if(NOT CMAKE_SIZEOF_VOID_P EQUAL 8)
    message(FATAL_ERROR "The terrain preparation package requires a 64-bit target")
endif()
set(CMAKE_BUILD_TYPE Release CACHE STRING "" FORCE)

find_library(RR_OPENMP_LIBRARY NAMES omp libomp
    PATHS "${LLVM_ROOT}/lib" NO_DEFAULT_PATH REQUIRED)
set(OpenMP_libomp_LIBRARY "${RR_OPENMP_LIBRARY}" CACHE FILEPATH "" FORCE)
set(OpenMP_C_LIB_NAMES libomp CACHE STRING "" FORCE)
set(OpenMP_CXX_LIB_NAMES libomp CACHE STRING "" FORCE)
set(OpenMP_C_INCLUDE_DIR "${LLVM_ROOT}/lib/clang/21/include" CACHE PATH "" FORCE)
set(OpenMP_CXX_INCLUDE_DIR "${LLVM_ROOT}/lib/clang/21/include" CACHE PATH "" FORCE)
find_package(OpenMP REQUIRED COMPONENTS C CXX)
find_package(Vulkan 1.3.296 REQUIRED COMPONENTS glslangValidator)

include(FetchContent)
function(rr_source name repo revision hash destination)
    FetchContent_Declare(${name}
        URL "https://codeload.github.com/${repo}/tar.gz/${revision}"
        URL_HASH "SHA256=${hash}"
        DOWNLOAD_EXTRACT_TIMESTAMP FALSE
        SOURCE_DIR "${destination}"
        SOURCE_SUBDIR __download_only__)
    FetchContent_MakeAvailable(${name})
endfunction()
set(RR_SOURCE "${CMAKE_BINARY_DIR}/source")
rr_source(realesrgan xinntao/Real-ESRGAN-ncnn-vulkan
    37026f49824c5cf84062e7c6a5dd71445dcf610f
    459bcc0d18d4bb9adde7e6f6c8c1c3e3a46989cd09c0120f6db90127ccae5e78
    "${RR_SOURCE}")
rr_source(ncnn_source Tencent/ncnn
    6125c9f47cd14b589de0521350668cf9d3d37e3c
    8c5111052ec0e315bd4c3adcb42b704064dd8bd0e77f81c261e7aed2e39e0cd6
    "${RR_SOURCE}/src/ncnn")
rr_source(webp_source webmproject/libwebp
    8ea81561d2fdd382da60f57958741a7c23a18eb6
    20d42516d2f61cec4d2dcbe9d71015e1a89b9d23160d167e992ba3e51a5edbb9
    "${RR_SOURCE}/src/libwebp")
rr_source(glslang_source KhronosGroup/glslang
    4afd69177258d0636f78d2c4efb823ab6382a187
    1b4c1a21b3caa9ae26d8f1ee7126c8d3c6c9691a9223dfd6ca525c58e931a9a0
    "${RR_SOURCE}/src/ncnn/glslang")
include("${CMAKE_CURRENT_SOURCE_DIR}/compatibility.cmake")

set(NCNN_VERSION 20220424 CACHE STRING "" FORCE)
set(NCNN_OPENMP ON CACHE BOOL "" FORCE)
set(NCNN_SIMPLEOMP OFF CACHE BOOL "" FORCE)
set(USE_SYSTEM_NCNN OFF CACHE BOOL "" FORCE)
set(USE_SYSTEM_WEBP OFF CACHE BOOL "" FORCE)
add_subdirectory("${RR_SOURCE}/src" upstream)
target_link_libraries(realesrgan-ncnn-vulkan OpenMP::OpenMP_CXX)

if(WIN32)
    set(RR_PLATFORM windows/llvm21)
    set(RR_EXECUTABLE realesrgan-ncnn-vulkan.exe)
    set(RR_RUNTIME "${LLVM_ROOT}/bin/libomp.dll")
elseif(APPLE)
    set(RR_PLATFORM macos/llvm21)
    set(RR_EXECUTABLE realesrgan-ncnn-vulkan)
    file(REAL_PATH "${RR_OPENMP_LIBRARY}" RR_RUNTIME)
    set_target_properties(realesrgan-ncnn-vulkan PROPERTIES INSTALL_RPATH "@loader_path")
else()
    set(RR_PLATFORM linux/llvm21)
    set(RR_EXECUTABLE realesrgan-ncnn-vulkan)
    file(REAL_PATH "${RR_OPENMP_LIBRARY}" RR_RUNTIME)
    set_target_properties(realesrgan-ncnn-vulkan PROPERTIES INSTALL_RPATH "$ORIGIN")
endif()
get_filename_component(RR_RUNTIME_NAME "${RR_RUNTIME}" NAME)
if(NOT EXISTS "${RR_RUNTIME}")
    message(FATAL_ERROR "LLVM's OpenMP runtime is missing: ${RR_RUNTIME}")
endif()
install(TARGETS realesrgan-ncnn-vulkan RUNTIME DESTINATION "${RR_PLATFORM}" COMPONENT runner)
install(FILES "${RR_RUNTIME}" DESTINATION "${RR_PLATFORM}" COMPONENT runner)
install(FILES "${CMAKE_CURRENT_SOURCE_DIR}/../../assets/terrain-tools/LLVM-OpenMP-LICENSE.txt"
    DESTINATION . COMPONENT runner)
configure_file(provenance.cmake.in "${CMAKE_BINARY_DIR}/provenance.cmake" @ONLY)
install(SCRIPT "${CMAKE_BINARY_DIR}/provenance.cmake" COMPONENT runner)
