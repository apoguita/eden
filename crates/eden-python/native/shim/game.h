// OURS: what the DLL's own code asks of the game, answered by Eden. The files
// beside this one stand where the DLL's `include/GW` has the memory layouts of
// `Gw.exe`; the DLL's sources include them by the same names. The answers are
// in `../game.cpp`.
#pragma once

#include "GW/common/constants/chat.h"
#include "GW/common/constants/constants.h"
#include "GW/common/game_pos.h"

#include <cstdint>
#include <functional>
#include <string>
#include <vector>

#include <windows.h>

struct IDirect3DDevice9;
struct IDirect3DTexture9;

namespace GW::Context {
struct CharContext { wchar_t player_email[0x40]; };
struct PreGameContext { void* chars_buffer; std::uint32_t chars_count; };
CharContext* GetCharContext();
// Scripts run in the world only: there is no character select for them.
inline PreGameContext* GetPreGameContext() { return nullptr; }

struct Camera { Vec3f position; Vec3f look_at_target; };
Camera* GetCamera();

struct PathingTrapezoid { float XTL, XTR, YT, XBL, XBR, YB; };
struct PathingMap { std::uint32_t trapezoid_count; PathingTrapezoid* trapezoids; };
using PathingMapArray = std::vector<PathingMap>;

struct MapContext {
    struct Sub1 {
        struct Sub2 { PathingMapArray pmaps; } *sub2;
    };
    float map_boundaries[5];
    Sub1* sub1;
};
MapContext* GetMapContext();

struct AreaInfo {
    std::uint32_t icon_start_x, icon_start_y, icon_end_x, icon_end_y;
    std::uint32_t icon_start_x_dupe, icon_start_y_dupe, icon_end_x_dupe, icon_end_y_dupe;
};

struct GameplayContext { float mission_map_zoom; };
struct MissionMapContext {
    struct Sub { Vec2f mission_map_pan_offset; } *h003c;
    std::uint32_t frame_id;
};
GameplayContext* GetGameplayContext();
MissionMapContext* GetMissionMapContext();
}  // namespace GW::Context

namespace GW::map {
bool GetIsMapLoaded();
bool GetIsObserving();
Constants::InstanceType GetInstanceType();
Constants::MapID GetMapID();
Context::AreaInfo* GetCurrentMapInfo();
const Context::PathingMapArray* GetPathingMap();
// 0 when the plane has no ground there.
std::uint32_t QueryAltitude(const GamePos& at, float radius, float& out);
}  // namespace GW::map

namespace GW::agent {
struct Controlled { float z; std::uint32_t plane; };
Controlled* GetControlledCharacter();
}  // namespace GW::agent

namespace GW::game_thread {
// Scripts already run on the game's thread.
inline void Enqueue(const std::function<void()>& run) { run(); }
}  // namespace GW::game_thread

namespace GW::render {
HWND GetWindowHandle();
IDirect3DDevice9* GetDevice();
bool GetIsInRenderLoop();
int GetIsFullscreen();
std::uint32_t GetViewportWidth();
std::uint32_t GetViewportHeight();
float GetFieldOfView();
}  // namespace GW::render

namespace GW::ui {
enum class UIMessage : std::uint32_t { kCheckUIState };
inline bool SendUIMessage(UIMessage, void*, void* = nullptr) { return false; }
struct Frame {
    struct Position {
        Vec2f top_left, bottom_right, scale;
        Vec2f GetContentTopLeft(const Frame*) const { return top_left; }
        Vec2f GetContentBottomRight(const Frame*) const { return bottom_right; }
        Vec2f GetViewportScale(const Frame*) const { return scale; }
    } position;
    bool visible;
    bool IsVisible() const { return visible; }
};
Frame* GetFrameById(std::uint32_t id);
inline Frame* GetRootFrame() { return nullptr; }
}  // namespace GW::ui

namespace GW::chat {
// The console's lines stay out of the game's chat.
inline std::string FormatChatMessage(const std::string& message, int, int, int) { return message; }
inline void SendFakeChat(int, const std::string&) {}
}  // namespace GW::chat

// What Eden gives of a frame (`game.cpp`), set before the scripts run.
namespace eden {

// Questions Eden answers at once, only while a frame runs (`src/world.rs`).
// The first value says whether there is an answer.
struct World {
    std::uint32_t (*planes)();
    std::int32_t (*ground)(float x, float y, std::uint32_t plane, float* z);
    std::int32_t (*ray)(const float* from, const float* direction, float* hit);
    // The plane's cells, `XTL, XTR, YT, XBL, XBR, YB` each; their count.
    std::uint32_t (*cells)(std::uint32_t plane, float* out, std::uint32_t room);
    // A question and its length; the length of the answer, which `answer` fetches.
    std::uint32_t (*ask)(const char* question, std::uint32_t length);
    // The same for an answer that is no text.
    std::uint32_t (*bytes)(const char* question, std::uint32_t length);
    void (*answer)(char* out, std::uint32_t room);
};

void SetWorld(std::uintptr_t world, HWND window);
// Empty: no answer.
std::string Ask(const std::string& question);
std::string AskBytes(const std::string& question);
void SetMap(std::uint32_t id, bool loaded, bool outpost, bool observing);
void SetArea(const std::vector<float>& rect, const std::vector<std::uint32_t>& icons);
void SetCamera(const std::vector<float>& eye, const std::vector<float>& target, float fov);
void SetPlayer(bool known, float z, std::uint32_t plane);

// The world pass of `PyWorldRender`; the drawing goes under the windows.
void DrawWorld();

}  // namespace eden
