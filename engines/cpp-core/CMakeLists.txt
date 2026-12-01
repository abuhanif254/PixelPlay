cmake_minimum_required(VERSION 3.22)
project(spielcade_cpp_core LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

add_library(spielcade_abi INTERFACE)
target_include_directories(spielcade_abi INTERFACE ${CMAKE_CURRENT_SOURCE_DIR}/include)

if(EMSCRIPTEN)
  add_executable(spielcade_cpp_stub src/foundry_stub.cpp)
  target_link_libraries(spielcade_cpp_stub PRIVATE spielcade_abi)
  set_target_properties(spielcade_cpp_stub PROPERTIES SUFFIX ".mjs")
  target_compile_options(spielcade_cpp_stub PRIVATE -O3 -flto -msimd128)
  target_link_options(spielcade_cpp_stub PRIVATE
    -O3
    -flto
    -sMODULARIZE=1
    -sEXPORT_ES6=1
    -sUSE_WEBGL2=1
    -sMAX_WEBGL_VERSION=2
    -sALLOW_MEMORY_GROWTH=1
    -sENVIRONMENT=web,worker
    -lembind
  )
endif()
