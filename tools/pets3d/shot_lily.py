studio(560, 48); lily(); S.render.resolution_y = 448; c = S.camera; c.location = (0, -4.4, 4.6); c.rotation_euler = (Vector((0, 0, .1))-c.location).to_track_quat('-Z', 'Y').to_euler(); shoot('lily')
