"""Eden's first test script: says where the player is and what is near, then
walks to a point 400 away and says when it is there.

Only Reforged's own functions are used.
"""

from Py4GWCoreLib import ActionQueueManager, Agent, AgentArray, ConsoleLog, Map, Player

NAME = "First step"
DISTANCE = 400.0
target = None
walks = 0
done = False
frames = 0


def main():
    global target, walks, done, frames
    if done or not Map.IsMapReady() or not Player.IsPlayerLoaded():
        return
    frames += 1
    x, y = Player.GetXY()
    if target is None:
        me = Player.GetAgentID()
        near = [a for a in AgentArray.GetAgentArray() if a != me]
        near.sort(key=lambda a: (Agent.GetXY(a)[0] - x) ** 2 + (Agent.GetXY(a)[1] - y) ** 2)
        ConsoleLog(NAME, f"map {Map.GetMapID()}, outpost {Map.IsOutpost()}, explorable {Map.IsExplorable()}")
        ConsoleLog(NAME, f"player {me} at {x:.0f}, {y:.0f}, health {Agent.GetHealth(me):.2f}")
        ConsoleLog(
            NAME,
            f"{len(near)} other agents: {len(AgentArray.GetEnemyArray())} enemies, "
            f"{len(AgentArray.GetNPCMinipetArray())} NPCs, {len(AgentArray.GetGadgetArray())} gadgets",
        )
        for agent in near[:5]:
            ax, ay = Agent.GetXY(agent)
            ConsoleLog(NAME, f"  agent {agent} at {ax:.0f}, {ay:.0f}")
        target = (x, y)
    # A point that cannot be walked to: after 200 frames, the next direction.
    if walks == 0 or (frames % 200 == 0 and walks < 4):
        dx, dy = ((1, 0), (0, 1), (-1, 0), (0, -1))[walks]
        target = (x + dx * DISTANCE, y + dy * DISTANCE)
        walks += 1
        ConsoleLog(NAME, f"walking to {target[0]:.0f}, {target[1]:.0f}")
        Player.Move(*target)
    # The queue that Reforged's Environment Upkeeper widget runs.
    ActionQueueManager().ProcessQueue("ACTION")
    if (target[0] - x) ** 2 + (target[1] - y) ** 2 < 60**2:
        ConsoleLog(NAME, f"arrived at {x:.0f}, {y:.0f}")
        done = True
