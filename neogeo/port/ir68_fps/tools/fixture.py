"""Projection verticale des plans et de leurs objets. Unités monde communes à Z."""
from dataclasses import dataclass
import struct

@dataclass(frozen=True)
class View:
    scale: float
    ceiling: int
    ground: int
    height: int
    floor_factor: float
    ceiling_factor: float
    wall_eighths: int

def view(z, *, focal, horizon, eye, room):
    """Œil mesuré depuis le sol. En vue centrée, un seul arrondi pour les deux plans."""
    if z<=0 or focal<=0 or not 0<eye<room:
        raise ValueError("Géométrie de caméra invalide")
    scale=focal/z
    down=eye*scale
    centered=2*eye==room
    up=down if centered else (room-eye)*scale
    offset=round(down)
    rise=offset if centered else round(up)
    floor_factor=down/z
    ceiling_factor=floor_factor if centered else up/z
    return View(scale,horizon-rise,horizon+offset,round(down+up),
                floor_factor,ceiling_factor,round(4*(down+up)))

@dataclass(frozen=True)
class Surface:
    on_floor: bool
    width: int
    upright: int
    extent: int
    rows: int
    tiles: tuple  # tiles[n] contient la base pour n bandes, 0 si indisponible.

def project(v,s,viewport):
    """Même commande pour les deux plans. Un nombre nul de bandes masque le motif."""
    center=v.ground if s.on_floor else v.ceiling
    factor=v.floor_factor if s.on_floor else v.ceiling_factor
    height=max(2,round(v.scale*s.upright+factor*s.extent))
    if s.extent:
        height=min(16*s.rows,height)
        top=center-height//2
    else:
        top=center-height if s.on_floor else center
    if top>=viewport or top+height<=0:
        return (0,)*8
    width=max(1,round(v.scale*s.width))
    if s.extent:
        width=min(width,16*(len(s.tiles)-1))
    count=next((n for n,base in enumerate(s.tiles) if base and 16*n>=width),0)
    if not count or height>16*s.rows or s.rows not in (4,8,16):
        raise ValueError(('Projection hors capacité',v,width,height,s))
    control=(((504-top)&511)<<7)|((height+15)//16)
    return (count,s.tiles[count],s.rows,control,height*(16//s.rows)-1,
            width,round(256*width/count),height)

def bake(rom,base,layers,views,*,viewport,near=16,far=3000):
    """Le profil i occupe 64 Kio. Les profondeurs sont indexées en Q8."""
    if not 0<near<far<=min(4096,len(views)) or base<0 or base+len(layers)*65536>len(rom):
        raise ValueError("Réservation des profils")
    for z in range(near,far):
        for i,layer in enumerate(layers):
            row=project(views[z],layer,viewport)
            struct.pack_into('>8H',rom,base+(i<<16)+16*z,*row)
