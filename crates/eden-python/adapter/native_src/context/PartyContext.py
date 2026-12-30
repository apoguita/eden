# Runs after Reforged's PartyContext.py, in the same module.
import eden_state as _eden
import records as _records


def _context(now):
    party = _eden.asked("party")
    if party is None:
        return PartyContextStruct(player_party=None)
    # A member's flags are the game's: 1 connected, 2 ticked.
    info = PartyInfoStruct(
        party_id=party["id"],
        players=[PlayerPartyMember(login_number=p["player"], state=p["flags"]) for p in party["players"]],
        heroes=[
            HeroPartyMember(
                agent_id=h["agent"], owner_player_id=h["owner"], hero_id=h["hero"], level=h["level"]
            )
            for h in party["heroes"]
        ],
        henchmen=[
            HenchmanPartyMember(agent_id=h["agent"], profession=h["profession"], level=h["level"])
            for h in party["henchmen"]
        ],
        others=party["others"],
    )
    return PartyContextStruct(
        player_party=info,
        in_hard_mode=party["hard_mode"],
        is_defeated=party["defeated"],
        is_party_leader=party["leader"],
    )


_records.serve(PartyContext, _eden.per_frame(_context))
