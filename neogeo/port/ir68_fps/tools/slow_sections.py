"""Cross-check pacing_csv.rs on full display traces, and locate slow sections."""
import csv
import sys
from pathlib import Path
import numpy as np


def locate(frames, witness, span, target, motion_min):
    if len(frames) <= span or not np.all(np.diff(frames[:,1]) == 1):
        raise ValueError('Missing refreshes or segment too short')

    def window(values):
        total = np.r_[0, np.cumsum(values)]
        return total[span:] - total[:-span]

    ticks = window(np.diff(frames[:,2]))
    positions = window(np.any(np.diff(frames[:,3:6],axis=0) != 0,axis=1))
    visible = window(frames[1:,6])
    moving = positions >= motion_min
    slow = visible * 15625 < target * span * 264
    marked = np.flatnonzero(moving & slow)
    checks = dict(span=len(frames)-1, changes=frames[1:,6].sum(),
                  windows=len(positions), moving=moving.sum(),
                  slow_rgb=slow.sum(), slow_moving=len(marked))
    if moving.any():
        checks['min_moving'] = visible[moving].min()
    for field,n in checks.items():
        if int(witness[field]) != n:
            raise ValueError(f"{witness['level']} {field} expected {witness[field]} measured {n}")

    # An interval starts after the reference refresh and includes its final refresh.
    groups = []
    for group in np.split(marked,np.flatnonzero(np.diff(marked) > span)+1):
        if not len(group):
            continue
        a,b = group[0],group[-1]+span
        focus = group[np.argmin(visible[group])]
        mid = frames[focus+span//2]
        groups.append((mid[0],len(group),frames[a,1],frames[b,1],frames[focus+1,1],
                       visible[focus],ticks[focus],positions[focus],mid[3],mid[4],
                       mid[5],mid[3]//256,mid[4]//256))
    return groups, visible[marked]


def main(path, span=60, target=20, motion_min=20):
    if min(span,target,motion_min) <= 0 or motion_min > span:
        raise ValueError('Invalid settings')
    frames = np.loadtxt(sys.stdin,dtype=np.int64,delimiter=';',skiprows=1,ndmin=2)
    if frames.shape[1]!=7 or not np.isin(frames[:,6],[0,1]).all():
        raise ValueError('Expected display.frames.csv')
    parts=np.split(frames,np.flatnonzero(np.diff(frames[:,0])!=0)+1)
    groups=[]
    hist=np.zeros(span+1,dtype=np.int64)
    with path.open() as f:
        for block,witness in zip(parts,csv.DictReader(f,delimiter=';'),strict=True):
            if block[0,0]!=int(witness['level']) or block[0,6]!=0:
                raise ValueError('Level or first refresh mismatch')
            rows,slow=locate(block,witness,span,target,motion_min)
            groups.extend(rows)
            hist+=np.bincount(slow,minlength=span+1)
    print('level;windows;start_reference;last;first_worst;min_rgb;ticks;motion;x_q8;y_q8;angle;cell_x;cell_y')
    for row in sorted(groups,key=lambda r:-r[1]):
        print(*row,sep=';')
    print('sections',len(groups),'windows',hist.sum(),'histogram',
          {int(i):int(hist[i]) for i in np.flatnonzero(hist)},file=sys.stderr)


if __name__=='__main__':
    main(Path(sys.argv[1]),*map(int,sys.argv[2:]))
