cmake_minimum_required(VERSION 3.22.1)
project("syno-native" LANGUAGES CXX)

# Set C++ standard
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# Android NDK
set(CMAKE_ANDROID_NDK ${ANDROID_NDK_HOME})

# Library output
set(LIBRARY_OUTPUT_PATH ${CMAKE_BINARY_DIR}/jniLibs/${ANDROID_ABI})

# Find Rust library (built separately via cargo)
find_library(
    SYNO_CORE
    NAMES syno_core
    PATHS ${CMAKE_SOURCE_DIR}/../../../core/target/${ANDROID_ABI}/release
    NO_DEFAULT_PATH
)

# Create wrapper library
add_library(
    syno-native
    SHARED
    syno_native.cpp
)

target_link_libraries(
    syno-native
    ${SYNO_CORE}
    log
    android
    mediandk
)

target_include_directories(
    syno-native
    PRIVATE
    ${CMAKE_SOURCE_DIR}/../../../core/syno-ffi/include
)

# Install to jniLibs
install(TARGETS syno-native
    LIBRARY DESTINATION ${ANDROID_ABI}
)