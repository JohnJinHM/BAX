"""Read native Unity road and bridge triangles in world coordinates."""

from pathlib import Path

import numpy as np


def scene_mesh_triangles(level, archive, scratch, prefixes):
    from export_airbase import MeshHandler, serialized, world_matrix

    sources = {}
    for obj in level.objects.values():
        if obj.type.name != "GameObject" or not (obj.peek_name() or "").startswith(prefixes):
            continue
        go = obj.read()
        parts = {c.component.deref().type.name: c.component.deref() for c in go.m_Component}
        if "MeshFilter" not in parts or not go.m_IsActive or not parts["MeshRenderer"].read().m_Enabled:
            continue
        ptr = parts["MeshFilter"].read().m_Mesh
        source = level.externals[ptr.m_FileID - 1].path
        if source not in sources:
            sources[source] = serialized(archive.extract(source, scratch))
        mesh = sources[source].objects[ptr.m_PathID].read()
        stream = mesh.m_StreamData
        if stream and stream.path:
            file = scratch / Path(stream.path).name
            if not file.exists():
                archive.extract(file.name, scratch)
            with file.open("rb") as f:
                f.seek(stream.offset)
                mesh.m_VertexData.m_DataSize = f.read(stream.size)
            stream.path = ""
        handler = MeshHandler(mesh)
        handler.process()
        matrix = world_matrix(go)
        verts = np.asarray(handler.m_Vertices) @ matrix[:3, :3].T + matrix[:3, 3]
        yield verts[np.concatenate([g for g in handler.get_triangles() if g])]
