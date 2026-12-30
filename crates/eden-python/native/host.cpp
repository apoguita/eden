// OURS: Eden's side of the DLL's own code (`CMakeLists.txt`), in place of its
// `imgui_manager.cpp` and of what it reads from `Gw.exe`.
//
// Eden gives the window's size and input; `render` gives back what to draw as
// plain bytes (`src/windows.rs` reads them). No graphics device is touched here.

#include "GW/shared_memory/manager.h"
#include "base/CrashHandler.h"
#include "base/logger.h"
#include "base/memory_manager.h"
#include "base/panic.h"
#include "base/process_manager.h"
#include "base/py_bindings.h"
#include "base/python_runtime.h"
#include "callback/callback.h"
#include "GW/textures/texture_manager.h"
#include "GW/world_render/world_render.h"
#include "game.h"
#include "imgui/console_host_ui.h"
#include "imgui/font_manager.h"
#include "imgui/imgui_manager.h"
#include "json/json_factory.h"
#include "profiler/profiler.h"
#include "settings/settings.h"
#include "system/system.h"

#include <imgui.h>
#include <imgui_internal.h>
#include <implot.h>

#include <shellapi.h>
#include <wincodec.h>
#include <wrl/client.h>

#include <cstring>
#include <map>
#include <stdexcept>
#include <string>
#include <vector>

namespace py = pybind11;
using Microsoft::WRL::ComPtr;

namespace {

#include "native_theme.inc"

std::filesystem::path g_reforged;
std::string g_ini;
HWND g_window = nullptr;
GW::Context::CharContext g_account{};

std::vector<std::pair<const char*, void (*)(py::module_&)>>& Modules() {
    static std::vector<std::pair<const char*, void (*)(py::module_&)>> modules;
    return modules;
}

// Textures: ImGui's own (fonts) and files, under one count of ids.
struct FileTexture {
    std::uint32_t id = 0;  // 0: the file did not load
    int width = 0, height = 0;
    std::vector<unsigned char> pixels;  // RGBA, until Eden has it
    int last_used = 0;
};
std::map<std::wstring, FileTexture> g_files;
std::vector<std::uint32_t> g_gone;
std::uint32_t g_next_id = 1;
constexpr int kKeptFrames = 1800;

bool LoadFile(const std::wstring& path, FileTexture& out) {
    static const HRESULT com = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    (void)com;
    ComPtr<IWICImagingFactory> factory;
    ComPtr<IWICBitmapDecoder> decoder;
    ComPtr<IWICBitmapFrameDecode> frame;
    ComPtr<IWICFormatConverter> converter;
    UINT width = 0, height = 0;
    if (FAILED(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&factory))) ||
        FAILED(factory->CreateDecoderFromFilename(path.c_str(), nullptr, GENERIC_READ, WICDecodeMetadataCacheOnLoad, &decoder)) ||
        FAILED(decoder->GetFrame(0, &frame)) || FAILED(factory->CreateFormatConverter(&converter)) ||
        FAILED(converter->Initialize(frame.Get(), GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, nullptr, 0.0, WICBitmapPaletteTypeCustom)) ||
        FAILED(converter->GetSize(&width, &height)) || width == 0 || height == 0 || width > 8192 || height > 8192) {
        return false;
    }
    out.pixels.resize(std::size_t{width} * height * 4);
    if (FAILED(converter->CopyPixels(nullptr, width * 4, static_cast<UINT>(out.pixels.size()), out.pixels.data()))) {
        return false;
    }
    out.width = static_cast<int>(width);
    out.height = static_cast<int>(height);
    return true;
}

std::uint32_t Texture(const std::wstring& name) {
    auto [at, added] = g_files.try_emplace(name);
    if (added && LoadFile(name, at->second)) {
        at->second.id = g_next_id++;
    }
    at->second.last_used = ImGui::GetFrameCount();
    return at->second.id;
}

class Bytes {
public:
    void U32(std::uint32_t value) { Raw(&value, sizeof value); }
    void F32(float value) { Raw(&value, sizeof value); }
    void Raw(const void* data, std::size_t size) {
        const auto* bytes = static_cast<const char*>(data);
        out_.insert(out_.end(), bytes, bytes + size);
    }
    std::size_t Hole() { U32(0); return out_.size() - 4; }
    void Fill(std::size_t hole, std::uint32_t value) { std::memcpy(out_.data() + hole, &value, 4); }
    py::bytes Take() const { return py::bytes(out_.data(), out_.size()); }
private:
    std::vector<char> out_;
};

// One texture part: id, whole size, the part's place, its RGBA pixels. A part
// of no size is a texture that is gone.
void Part(Bytes& out, std::uint32_t id, int whole_w, int whole_h, int x, int y, int w, int h,
          const unsigned char* pixels, int pitch) {
    for (const int value : {static_cast<int>(id), whole_w, whole_h, x, y, w, h}) {
        out.U32(static_cast<std::uint32_t>(value));
    }
    for (int row = 0; row < h; ++row) {
        out.Raw(pixels + std::size_t(row) * pitch, std::size_t(w) * 4);
    }
}

void Textures(Bytes& out) {
    const std::size_t hole = out.Hole();
    std::uint32_t count = 0;
    for (ImTextureData* tex : ImGui::GetPlatformIO().Textures) {
        if (tex->Status == ImTextureStatus_WantCreate) {
            const std::uint32_t id = g_next_id++;
            Part(out, id, tex->Width, tex->Height, 0, 0, tex->Width, tex->Height,
                 static_cast<const unsigned char*>(tex->GetPixels()), tex->GetPitch());
            tex->SetTexID(static_cast<ImTextureID>(id));
            tex->SetStatus(ImTextureStatus_OK);
            ++count;
        } else if (tex->Status == ImTextureStatus_WantUpdates) {
            const ImTextureRect& r = tex->UpdateRect;
            Part(out, static_cast<std::uint32_t>(tex->GetTexID()), tex->Width, tex->Height, r.x, r.y, r.w, r.h,
                 static_cast<const unsigned char*>(tex->GetPixelsAt(r.x, r.y)), tex->GetPitch());
            tex->SetStatus(ImTextureStatus_OK);
            ++count;
        } else if (tex->Status == ImTextureStatus_WantDestroy && tex->UnusedFrames > 0) {
            Part(out, static_cast<std::uint32_t>(tex->GetTexID()), 0, 0, 0, 0, 0, 0, nullptr, 0);
            tex->SetTexID(ImTextureID_Invalid);
            tex->SetStatus(ImTextureStatus_Destroyed);
            ++count;
        }
    }
    for (auto at = g_files.begin(); at != g_files.end();) {
        FileTexture& file = at->second;
        if (file.id != 0 && !file.pixels.empty()) {
            Part(out, file.id, file.width, file.height, 0, 0, file.width, file.height, file.pixels.data(), file.width * 4);
            file.pixels = {};
            ++count;
        }
        if (ImGui::GetFrameCount() - file.last_used > kKeptFrames) {
            if (file.id != 0) {
                Part(out, file.id, 0, 0, 0, 0, 0, 0, nullptr, 0);
                ++count;
            }
            at = g_files.erase(at);
        } else {
            ++at;
        }
    }
    out.Fill(hole, count);
}

// Every draw command as a mesh of its own: clip, texture, vertices, indices.
void Meshes(Bytes& out) {
    const std::size_t hole = out.Hole();
    std::uint32_t count = 0;
    for (const ImDrawList* list : ImGui::GetDrawData()->CmdLists) {
        for (const ImDrawCmd& cmd : list->CmdBuffer) {
            if (cmd.UserCallback != nullptr || cmd.ElemCount == 0) {
                continue;
            }
            const ImDrawIdx* idx = list->IdxBuffer.Data + cmd.IdxOffset;
            unsigned int low = ~0u, high = 0;
            for (unsigned int i = 0; i < cmd.ElemCount; ++i) {
                low = (std::min)(low, static_cast<unsigned int>(idx[i]));
                high = (std::max)(high, static_cast<unsigned int>(idx[i]));
            }
            for (const float edge : {cmd.ClipRect.x, cmd.ClipRect.y, cmd.ClipRect.z, cmd.ClipRect.w}) {
                out.F32(edge);
            }
            out.U32(static_cast<std::uint32_t>(cmd.GetTexID()));
            out.U32(high - low + 1);
            out.U32(cmd.ElemCount);
            static_assert(sizeof(ImDrawVert) == 20);
            out.Raw(list->VtxBuffer.Data + cmd.VtxOffset + low, std::size_t(high - low + 1) * sizeof(ImDrawVert));
            for (unsigned int i = 0; i < cmd.ElemCount; ++i) {
                out.U32(idx[i] - low);
            }
            ++count;
        }
    }
    out.Fill(hole, count);
}

// Where the windows are, so that a press is judged by its own place.
void Areas(Bytes& out) {
    const std::size_t hole = out.Hole();
    std::uint32_t count = 0;
    for (const ImGuiWindow* window : ImGui::GetCurrentContext()->Windows) {
        if (window->WasActive && !window->Hidden && (window->Flags & ImGuiWindowFlags_NoMouseInputs) == 0) {
            const ImRect& area = window->OuterRectClipped;
            for (const float edge : {area.Min.x, area.Min.y, area.Max.x, area.Max.y}) {
                out.F32(edge);
            }
            ++count;
        }
    }
    out.Fill(hole, count);
}

// `log`: the file the console's lines go to as well, unless `Py4GW.ini` says no.
void Setup(const std::wstring& reforged, const std::string& ini, const std::string& log,
           const std::wstring& account, std::uintptr_t window, std::uintptr_t world) {
    if (ImGui::GetCurrentContext() != nullptr) {
        return;
    }
    g_reforged = reforged;
    g_ini = ini;
    g_window = reinterpret_cast<HWND>(window);
    eden::SetWorld(world, g_window);
    wcsncpy_s(g_account.player_email, account.c_str(), _TRUNCATE);
    Logger::Instance().SetLogFile(log);
    PY4GW::System::Instance().SetOutputToFile(true);
    ImGui::CreateContext();
    ImGui::StyleColorsDark();
    ImGuiIO& io = ImGui::GetIO();
    io.IniFilename = g_ini.empty() ? nullptr : g_ini.c_str();
    io.LogFilename = nullptr;
    io.BackendRendererName = "eden";
    io.BackendFlags |= ImGuiBackendFlags_RendererHasTextures | ImGuiBackendFlags_RendererHasVtxOffset;
    // As the DLL.
    io.ConfigFlags |= ImGuiConfigFlags_NoMouseCursorChange | ImGuiConfigFlags_NavNoCaptureKeyboard |
                      ImGuiConfigFlags_DockingEnable;
    PY4GW::imgui::FontManager::Instance().Initialize();
    ApplyImGuiTheme();
    ImPlot::CreateContext();
}

void NewFrame(float width, float height, float seconds) {
    ImGuiIO& io = ImGui::GetIO();
    io.DisplaySize = ImVec2(width, height);
    io.DeltaTime = seconds > 0.0f ? seconds : 1.0f / 60.0f;
    ImGui::NewFrame();
}

py::bytes Render() {
    ImGui::Render();
    const ImGuiIO& io = ImGui::GetIO();
    Bytes out;
    // What ImGui keeps from the game: the mouse; the keys while text is typed.
    out.U32((io.WantCaptureMouse ? 1u : 0u) | (io.WantCaptureKeyboard && io.WantTextInput ? 2u : 0u));
    Areas(out);
    Textures(out);
    Meshes(out);
    return out.Take();
}

void MouseMove(float x, float y) { ImGui::GetIO().AddMousePosEvent(x, y); }
void MouseGone() { ImGui::GetIO().AddMousePosEvent(-FLT_MAX, -FLT_MAX); }
void MouseButton(int button, bool down) { ImGui::GetIO().AddMouseButtonEvent(button, down); }
void Wheel(float x, float y) { ImGui::GetIO().AddMouseWheelEvent(x, y); }
void Held(bool ctrl, bool shift, bool alt) {
    ImGuiIO& io = ImGui::GetIO();
    io.AddKeyEvent(ImGuiMod_Ctrl, ctrl);
    io.AddKeyEvent(ImGuiMod_Shift, shift);
    io.AddKeyEvent(ImGuiMod_Alt, alt);
}
// `name` as ImGui names its keys; others are left out.
void Key(const std::string& name, bool down) {
    for (int key = ImGuiKey_NamedKey_BEGIN; key < ImGuiKey_GamepadStart; ++key) {
        if (name == ImGui::GetKeyName(static_cast<ImGuiKey>(key))) {
            ImGui::GetIO().AddKeyEvent(static_cast<ImGuiKey>(key), down);
        }
    }
}
void Text(const std::string& text) { ImGui::GetIO().AddInputCharactersUTF8(text.c_str()); }
void Focus(bool focused) { ImGui::GetIO().AddFocusEvent(focused); }

// The DLL's `UpdateLoopStep` and `DrawLoop` (`src/Py4GW.cpp`), without what
// reads the game. `Begin` answers whether scripts may start: the account is known.
bool Begin() {
    PY4GW::System::Instance().UpdateFrameTimestamp();
    PY4GW::System::Instance().UpdateAccountAnchor();
    PY4GW::SettingsManager::Instance().Update();
    PY4GW::JsonFactory::Instance().Update();
    return PY4GW::System::Instance().HasAccountEmail();
}

void Timed(const char* name, void (*run)()) {
    PY4GW::Profiler::Start(name);
    run();
    PY4GW::Profiler::End(PY4GW::System::GetTickCount64(), name);
}

using Callbacks = PY4GW::PyCallback;
namespace runtime = PY4GW::python_runtime;

void Update() {
    Callbacks::ExecutePhase(Callbacks::Phase::PreUpdate, Callbacks::Context::Update);
    Callbacks::ExecutePhase(Callbacks::Phase::Data, Callbacks::Context::Update);
    Callbacks::ExecutePhase(Callbacks::Phase::Update, Callbacks::Context::Update);
    Timed("Update.Script", &runtime::ExecutePythonUpdate);
    Timed("Update.WidgetManager", &runtime::ExecuteWidgetManagerUpdate);
}

// `scripts`: whether they run yet. Answers whether the player asked to shut
// Py4GW down.
bool Draw(bool scripts) {
    if (scripts) {
        // What was asked for last frame, as the game's own pass draws it.
        eden::DrawWorld();
        Callbacks::ExecutePhase(Callbacks::Phase::PreUpdate, Callbacks::Context::Draw);
        Callbacks::ExecutePhase(Callbacks::Phase::Data, Callbacks::Context::Draw);
        Timed("Draw.Script", &runtime::ExecutePythonDraw);
        Timed("Draw.WidgetManager", &runtime::ExecuteWidgetManagerDraw);
        Callbacks::ExecutePhase(Callbacks::Phase::Update, Callbacks::Context::Draw);
        Callbacks::ExecutePhase(Callbacks::Phase::Update, Callbacks::Context::Main);
        runtime::ProcessDeferredActions();
    }
    bool shutdown = false;
    PY4GW::imgui::console_host_ui::Render(&shutdown);
    return shutdown;
}

// The scripts end, and settings not yet written are written. Nothing of Python
// may be held past here: it would be let go of after Python's own end.
void End() {
    runtime::StopScript();
    runtime::StopWidgetManager();
    Callbacks::Clear();
    GW::world_render::ClearDraws();
    PY4GW::SettingsManager::Instance().FlushAll();
    PY4GW::JsonFactory::Instance().FlushAll();
}

}  // namespace

bool EdenModule(const char* name, void (*fill)(py::module_&)) {
    Modules().emplace_back(name, fill);
    return true;
}

PYBIND11_MODULE(eden_py4gw, eden) {
    py::dict modules;
    for (const auto& [name, fill] : Modules()) {
        // Python keeps the definition as long as the module: for good.
        auto module = py::module_::create_extension_module(name, nullptr, new py::module_::module_def);
        fill(module);
        modules[name] = module;
    }
    // Reforged's stubs take any four numbers as a colour. The DLL's bindings turn a
    // tuple into a `Vec4`, but not a list, as its older ones did.
    py::implicitly_convertible<py::list, ImVec4>();
    eden.attr("modules") = modules;
    eden.def("begin", &Begin);
    eden.def("update", &Update);
    eden.def("draw", &Draw);
    eden.def("end", &End);
    eden.def("setup", &Setup);
    eden.def("ask", &eden::Ask);
    // Takes a word of shared memory if it still holds `expected`.
    eden.def("reserve", [](std::uintptr_t word, long long expected, long long ours) {
        return InterlockedCompareExchange64(reinterpret_cast<volatile LONG64*>(word), ours, expected) == expected;
    });
    eden.def("bytes", [](const std::string& question) { return py::bytes(eden::AskBytes(question)); });
    eden.def("map", &eden::SetMap);
    eden.def("area", &eden::SetArea);
    eden.def("camera", &eden::SetCamera);
    eden.def("player", &eden::SetPlayer);
    eden.def("new_frame", &NewFrame);
    eden.def("render", &Render);
    eden.def("mouse_move", &MouseMove);
    eden.def("mouse_gone", &MouseGone);
    eden.def("mouse_button", &MouseButton);
    eden.def("wheel", &Wheel);
    eden.def("held", &Held);
    eden.def("key", &Key);
    eden.def("text", &Text);
    eden.def("focus", &Focus);
}

// What the DLL's code uses of its other parts.

GW::Context::CharContext* GW::Context::GetCharContext() { return &g_account; }

void CrashHandler::SetContext(const char*, const char*, const char*, const char*) {}

// The memory other programs read: not offered by Eden.
namespace GW::shared_memory {
Manager::~Manager() = default;
bool Manager::IsValid() const { return false; }
size_t Manager::Size() const { return 0; }
const std::wstring& Manager::Name() const { return name_; }
SharedMemoryHeader* Manager::Header() const { return nullptr; }
Manager& RuntimeManager() {
    static Manager manager;
    return manager;
}
}  // namespace GW::shared_memory

namespace PY4GW {

HWND MemoryManager::GetGWWindowHandle() { return g_window; }


namespace {
[[noreturn]] void Stop(const char* what, const char* message, const char* file, unsigned int line) {
    throw std::runtime_error(std::string(what) + (message ? std::string(": ") + message : "") + " (" + file + ":" +
                             std::to_string(line) + ")");
}
}  // namespace

void FatalAssert(const char* expr, const char* file, unsigned int line, const char*) { Stop(expr, nullptr, file, line); }
void FatalAssertMsg(const char* expr, const char* message, const char* file, unsigned int line, const char*) { Stop(expr, message, file, line); }
void Panic(const char* message, const char* file, unsigned int line, const char*) { Stop(message, nullptr, file, line); }

namespace process_manager {
// The DLL lies in the Reforged folder, and looks for its fonts from there.
std::filesystem::path GetModuleDirectory() { return g_reforged; }
std::filesystem::path GetProcessDirectory() { return g_reforged; }
}  // namespace process_manager

namespace imgui {
bool IsDockingEnabled() { return (ImGui::GetIO().ConfigFlags & ImGuiConfigFlags_DockingEnable) != 0; }
void SetDockingEnabled(bool enabled) {
    ImGuiIO& io = ImGui::GetIO();
    io.ConfigFlags = enabled ? io.ConfigFlags | ImGuiConfigFlags_DockingEnable
                             : io.ConfigFlags & ~ImGuiConfigFlags_DockingEnable;
}
// Windows outside the game's window: not in Eden.
bool IsMultiViewportEnabled() { return false; }
void SetMultiViewportEnabled(bool) {}
bool HasMultiViewportSupport() { return false; }
}  // namespace imgui

}  // namespace PY4GW

namespace GW::textures {
TextureManager& TextureManager::Instance() {
    static TextureManager manager;
    return manager;
}
// The bindings only pass the pointer on as ImGui's texture id: here it is the id.
void TextureManager::CleanupOldTextures(int) {}
IDirect3DTexture9* TextureManager::GetTexture(const std::wstring& name) {
    return reinterpret_cast<IDirect3DTexture9*>(static_cast<std::uintptr_t>(Texture(name)));
}
}  // namespace GW::textures
