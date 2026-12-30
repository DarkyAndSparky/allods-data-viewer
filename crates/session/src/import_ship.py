"""Bring a ship exported by `adv vessel <name> --export DIR` into Blender.

Run from a terminal (Blender 4.2 to 5.x):

    blender --background --python import_ship.py -- <export folder> [<file.blend to save>]

or open the Text Editor inside Blender, open this file (it sits next to `manifest.json`) and
Run Script. The scene is replaced when Blender runs in the background.

What it does:
  * imports the glTF: the hull and every part, parts under the bones or mount points they attach to;
  * sets the scene to the frame rate of the clips and the frame range of the longest one, and
    binds the first animation (idle) to the armature;
  * puts every wave of every sound on the timeline (one strip per wave); a firing sound plays
    three times, one second apart; a marker is set at every shot;
  * prints what it imported.
"""
import json
import os
import sys


def export_folder():
    argv = sys.argv
    if "--" in argv:
        rest = argv[argv.index("--") + 1:]
        if rest:
            return rest[0]
    return os.path.dirname(os.path.abspath(__file__))


def strips_of(editor):
    # Blender 4.4+ calls the collection `strips`, older versions `sequences`.
    return getattr(editor, "strips", None) or editor.sequences


def find_action(bpy, name):
    wanted = name.lower()
    for action in bpy.data.actions:
        if action.name.lower() == wanted or action.name.lower().endswith("|" + wanted):
            return action
    return None


def bind(armature, action):
    armature.animation_data_create()
    armature.animation_data.action = action
    try:  # Blender 4.4+: slotted actions
        if action.slots and armature.animation_data.action_slot is None:
            armature.animation_data.action_slot = action.slots[0]
    except (AttributeError, TypeError):
        pass


def main():
    import bpy

    root = export_folder()
    with open(os.path.join(root, "manifest.json"), encoding="utf-8") as handle:
        manifest = json.load(handle)
    if bpy.app.background:
        bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    bpy.ops.import_scene.gltf(filepath=os.path.join(root, manifest["glb"]))

    fps = int(manifest.get("fps", 30))
    animations = manifest.get("animations", [])
    scene.render.fps = fps
    scene.frame_start = 1
    scene.frame_end = 1 + max([int(a["frames"]) for a in animations] + [1])
    armature = next((o for o in scene.objects if o.type == "ARMATURE"), None)
    if armature and animations:
        first = find_action(bpy, animations[0]["name"])
        if first:
            bind(armature, first)

    editor = scene.sequence_editor_create()
    strips = strips_of(editor)
    channel = 1
    count = 0
    for sound in manifest.get("sounds", []):
        firing = any("Fire" in a for a in sound.get("actions", []))
        starts = [1 + int(sound.get("frame", 1)) - 1] + ([fps + 1, 2 * fps + 1] if firing else [])
        for wave in sound.get("definitions", []):
            for entry in wave.get("waves", []):
                path = os.path.join(root, "sounds", entry["wav"])
                if not os.path.isfile(path):
                    continue
                for start in starts:
                    strip = strips.new_sound(
                        name=entry["wav"][-58:],
                        filepath=path,
                        channel=channel,
                        frame_start=start,
                    )
                    strip.volume = 0.35
                    channel += 1
                    if channel > 120:
                        channel = 1
                    count += 1
                    if firing:
                        scene.timeline_markers.new(
                            "fire " + sound["event"] + " " + str(start), frame=start
                        )
    scene.frame_set(1)
    print(
        "import_ship:",
        manifest.get("vessel"),
        "-",
        len(manifest.get("parts", [])), "parts,",
        len(animations), "animations (fps", fps, ", frames 1 -", scene.frame_end, "),",
        count, "sound strips,",
        len(manifest.get("markers", [])), "fire sounds,",
        len(manifest.get("effects", [])), "effects (see fx/)",
    )
    for note in manifest.get("notes", []):
        print("  note:", note)
    rest = sys.argv[sys.argv.index("--") + 2:] if "--" in sys.argv else []
    if rest and rest[0]:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.abspath(rest[0]))
        print("saved", rest[0])


main()
