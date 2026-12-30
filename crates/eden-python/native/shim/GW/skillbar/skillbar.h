// OURS: stands for the DLL's `GW/skillbar/skillbar.h`, for `skill_bindings.cpp`.
#pragma once
#include "GW/context/skill.h"

namespace GW::skillbar {
// The skill's row, which Eden reads from `Gw.exe`'s file.
Context::Skill* GetSkillConstantData(Constants::SkillID skill_id);
}  // namespace GW::skillbar
