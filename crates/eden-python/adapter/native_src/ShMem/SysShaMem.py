"""The agent lists the DLL shares; here they come from this frame's agents."""

from placeholders import NotOnEden
from Py4GWCoreLib.native_src.context import AgentContext


class AgentArraySHMemWrapper:
    def _get(self, name):
        return list(AgentContext.eden_lists()[name])

    def to_int_list(self):
        return self._get("all")

    def get_owned_item_array(self):
        raise NotOnEden("AgentArraySHMemWrapper.get_owned_item_array")


for _name in "all ally neutral enemy spirit_pet minion npc_minipet living item gadget dead_ally dead_enemy".split():
    setattr(AgentArraySHMemWrapper, f"get_{_name}_array", lambda self, name=_name: self._get(name))


class SystemSharedMemoryManager:
    def get_agent_array_wrapper(self):
        return None if AgentContext.eden_agents() is None else AgentArraySHMemWrapper()


SystemShaMemMgr = SystemSharedMemoryManager()
