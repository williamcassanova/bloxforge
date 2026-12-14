# BLOXFORGE AI Development SDK
Use the native CLI. Never overwrite the user's original place or publish automatically.

## Project workflow
- bloxforge project new DIRECTORY --name NAME [--place ID]
- bloxforge project import DIRECTORY SOURCE.rbxl[x] --name NAME [--place ID]
- bloxforge project status DIRECTORY
- bloxforge project check DIRECTORY
- bloxforge project build DIRECTORY
- bloxforge project release DIRECTORY VERSION
- bloxforge schema
- bloxforge --help

Project layout: place.rbxlx is the editable source, assets/ holds local GLBs, scripts/ holds source Luau, tests/main.luau is an optional trusted integration test, previews/ holds renders, build/ holds compiled binary, releases/ holds immutable snapshots. project check and project build run tests if present. Use project release only with a real explicit target place ID; it creates local release files, not a publication.

## Authoring
Run bloxforge -p DIRECTORY/place.rbxlx tree or find before editing. Use inspect for properties. Prefer batch JSON arrays for multiple edits. Mutations retain .bak. Avoid duplicate object names. Do not edit the same place concurrently. Never use external assets with invented Roblox IDs.
- bloxforge asset generate cottage DIRECTORY/assets/house.glb --seed 42
- bloxforge mesh inspect DIRECTORY/assets/house.glb
- bloxforge mesh render DIRECTORY/assets/house.glb --output DIRECTORY/previews/house.png --aa 2
- bloxforge -p DIRECTORY/place.rbxlx script ServerScriptService Main DIRECTORY/scripts/main.luau
- bloxforge -p DIRECTORY/place.rbxlx validate --luau
- bloxforge -p DIRECTORY/place.rbxlx audit --luau

## Acceptance
Render and inspect visual output before declaring quality. Check model bounds, positioning, collisions, and actual script results. Static render is not Roblox runtime; non-box shapes are approximated. GLB preview is independent until assets are bound to legitimate Roblox IDs. Tests use a limited offline mock, not a security sandbox; only execute trusted tests. Do not claim Roblox playtest or publication unless actually verified. DataStore is temporary, physics is approximate, no real network replication. Release plan is dry-run only. Use actual Roblox for final playtesting.
