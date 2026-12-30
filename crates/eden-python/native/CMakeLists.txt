# OURS: the parts of Py4GW Reforged Native that do not touch `Gw.exe`, built as
# one 64-bit Python module for Eden (`docs/py4gw.md`): the script and widget
# hosts, callbacks, console, settings, JSON, profiler, keys, ImGui and overlay. The
# sources are read from the Native folder and not copied, so a rebuild after
# updating that folder is all it takes.
#
#   cmake -S crates/eden-python/native -B target/py4gw -A x64 -DNATIVE=<Reforged Native folder>
#   cmake --build target/py4gw --config Release
cmake_minimum_required(VERSION 3.24)
project(EdenPy4GW LANGUAGES C CXX)

set(NATIVE "" CACHE PATH "The Py4GW Reforged Native folder")
if(NOT EXISTS "${NATIVE}/src/imgui/imgui_bindings.cpp")
    message(FATAL_ERROR "Set NATIVE to the Py4GW Reforged Native folder.")
endif()
if(NOT CMAKE_SIZEOF_VOID_P EQUAL 8)
    message(FATAL_ERROR "Eden is a 64-bit program: use -A x64.")
endif()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
# The C++ runtime inside, so that nothing has to be installed beside Eden.
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
add_compile_options(/MP /utf-8)

find_package(Python 3.13 EXACT REQUIRED COMPONENTS Interpreter Development.Module)
set(PYBIND11_FINDPYTHON ON)
add_subdirectory("${NATIVE}/third_party/pybind11" pybind11)
foreach(part ZLIB BZIP2 PNG HARFBUZZ BROTLI)
    set(FT_DISABLE_${part} ON CACHE BOOL "" FORCE)
endforeach()
set(SKIP_INSTALL_ALL ON CACHE BOOL "" FORCE)
add_subdirectory("${NATIVE}/third_party/freetype" freetype EXCLUDE_FROM_ALL)

# The DLL's theme: its function, taken from its source as it is.
set(MANAGER "${NATIVE}/src/imgui/imgui_manager.cpp")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${MANAGER}")
file(READ "${MANAGER}" manager)
string(FIND "${manager}" "void ApplyImGuiTheme() {" start)
string(FIND "${manager}" "void ApplyViewportStyleTweaks() {" end)
string(REGEX MATCHALL "constexpr float kDefaultWindow[^;\n]*" constants "${manager}")
if(start EQUAL -1 OR end LESS start OR constants STREQUAL "")
    message(FATAL_ERROR "The theme moved in ${MANAGER}: update this file.")
endif()
math(EXPR length "${end} - ${start}")
string(SUBSTRING "${manager}" ${start} ${length} theme)
list(JOIN constants ";\n" constants)
file(CONFIGURE OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/native_theme.inc"
    CONTENT "@constants@;\n@theme@" @ONLY)

# A skill's row, as it is; the list of an agent's effects holds pointers, and is
# another size here.
file(READ "${NATIVE}/include/GW/context/skill.h" skill)
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${NATIVE}/include/GW/context/skill.h")
string(REGEX REPLACE "static_assert\\(sizeof\\(AgentEffects\\)[^\n]*" "" skill "${skill}")
file(CONFIGURE OUTPUT "${CMAKE_CURRENT_BINARY_DIR}/GW/context/skill.h" CONTENT "@skill@" @ONLY)

set(IMGUI "${NATIVE}/third_party/imgui")
file(GLOB PARTS CONFIGURE_DEPENDS
    "${NATIVE}/src/imgui/bindings/*.cpp" "${NATIVE}/src/imgui/ext/*.cpp"
    "${NATIVE}/src/settings/*.cpp" "${NATIVE}/src/json/*.cpp" "${NATIVE}/src/profiler/*.cpp"
    "${NATIVE}/src/system/*.cpp" "${NATIVE}/src/callback/*.cpp" "${NATIVE}/src/virtual_input/*.cpp"
)
pybind11_add_module(eden_py4gw MODULE NO_EXTRAS
    host.cpp game.cpp device.cpp
    "${NATIVE}/src/overlay/overlay.cpp" "${NATIVE}/src/overlay/overlay_bindings.cpp"
    "${NATIVE}/src/overlay/screen_overlay.cpp"
    "${NATIVE}/src/overlay/dx_overlay.cpp" "${NATIVE}/src/overlay/dx_overlay_bindings.cpp"
    "${NATIVE}/src/GW/render/render_bindings.cpp"
    "${NATIVE}/src/GW/skillbar/skill_bindings.cpp" "${NATIVE}/src/GW/skillbar/skill_names.cpp"
    "${NATIVE}/src/GW/world_render/world_render_bindings.cpp"
    "${NATIVE}/src/base/logger.cpp"
    "${NATIVE}/src/base/python_runtime.cpp"
    "${NATIVE}/src/imgui/imgui_bindings.cpp"
    "${NATIVE}/src/imgui/font_manager.cpp"
    "${NATIVE}/src/imgui/console_host_ui.cpp"
    "${NATIVE}/src/imgui/console_ui.cpp"
    "${NATIVE}/src/imgui/compact_ui.cpp"
    "${NATIVE}/src/imgui/addons/hotkey_demo.cpp"
    "${NATIVE}/src/imgui/addons/markdown_demo.cpp"
    ${PARTS}
    "${IMGUI}/imgui.cpp" "${IMGUI}/imgui_draw.cpp" "${IMGUI}/imgui_tables.cpp"
    "${IMGUI}/imgui_widgets.cpp" "${IMGUI}/imgui_demo.cpp"
    "${IMGUI}/misc/freetype/imgui_freetype.cpp"
    "${IMGUI}/addons/imgui-filebrowser/ImGuiFileBrowser.cpp"
    "${IMGUI}/addons/ImAnim/im_anim.cpp"
    "${IMGUI}/addons/ImGuiColorTextEdit/TextEditor.cpp"
    "${IMGUI}/addons/implot/implot.cpp" "${IMGUI}/addons/implot/implot_items.cpp"
    "${IMGUI}/addons/implot/implot_demo.cpp"
)
# Where the adapter looks for it (`adapter/importer.py`).
set_target_properties(eden_py4gw PROPERTIES
    LIBRARY_OUTPUT_DIRECTORY "$<1:${CMAKE_CURRENT_SOURCE_DIR}/../adapter/lib>")
target_include_directories(eden_py4gw PRIVATE
    "${CMAKE_CURRENT_BINARY_DIR}" "${CMAKE_CURRENT_SOURCE_DIR}/shim" "${NATIVE}/include" "${NATIVE}/third_party"
    "${IMGUI}" "${IMGUI}/backends"
    "${IMGUI}/addons/imgui-filebrowser" "${IMGUI}/addons/ImHotKey" "${IMGUI}/addons/imgui_markdown"
    "${IMGUI}/addons/ImAnim" "${IMGUI}/addons/imgui_club/imgui_memory_editor"
    "${IMGUI}/addons/ImGuiColorTextEdit" "${IMGUI}/addons/implot"
)
target_compile_definitions(eden_py4gw PRIVATE
    NOMINMAX WIN32_LEAN_AND_MEAN _CRT_SECURE_NO_WARNINGS IMGUI_ENABLE_FREETYPE
    PYBIND11_DETAILED_ERROR_MESSAGES
)
# See `embedded.h`. It comes first in every C++ file.
target_compile_options(eden_py4gw PRIVATE
    "$<$<COMPILE_LANGUAGE:CXX>:/FI${CMAKE_CURRENT_SOURCE_DIR}/embedded.h>")
target_link_libraries(eden_py4gw PRIVATE freetype windowscodecs ole32 shell32 user32 imm32 comdlg32
    gdiplus gdi32 comctl32 d3dcompiler)
