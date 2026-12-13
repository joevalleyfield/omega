#!/usr/bin/env python3
"""Survey line endings (LF, CRLF, lone CR) by file and by section.

Experiment for tasks/closed/261201-line-ending-dialects.md. Not part of
scripts/check.sh. Read-only.

  python3 tools/line_ending_survey.py files NAME=DIR ...
  python3 tools/line_ending_survey.py harvest      # transcripts, via harvest.py

A "section" runs from one heading (ATX, or a setext/rST title with an
underline) to the next. "mixed" files use more than one ending; of those,
"section_local" means every section is uniform on its own, "intra_section"
means some section mixes endings within itself.
"""
import sys
import re, os, collections
def scan(p):
    b=open(p,'rb').read()
    crlf=b.count(b'\r\n'); cr=b.count(b'\r')-crlf; lf=b.count(b'\n')-crlf
    return b,crlf,lf,cr
def lines(b):
    return re.findall(rb'[^\r\n]*(?:\r\n|\r|\n|$)',b)[:-1] if b else []
def kind(l):
    return 'crlf' if l.endswith(b'\r\n') else 'cr' if l.endswith(b'\r') else 'lf' if l.endswith(b'\n') else 'none'
def sections(ls):
    secs=[[]]
    for i,l in enumerate(ls):
        t=l.rstrip(b'\r\n')
        nxt=ls[i+1].rstrip(b'\r\n') if i+1<len(ls) else b''
        if re.match(rb'#{1,6} ',t) and not (secs[-1]==[] ): secs.append([])
        elif t and nxt and re.fullmatch(rb'([=\-~^"#*+`.])\1{2,}',nxt) and len(nxt)>=len(t)>0 and not re.fullmatch(rb'([=\-~^"#*+`.])\1{2,}',t) and secs[-1]!=[]: secs.append([])
        secs[-1].append(l)
    return secs
def report(name,paths):
    tot=collections.Counter(); files=[]
    for p in paths:
        b,crlf,lf,cr=scan(p)
        ls=lines(b); k=collections.Counter(kind(l) for l in ls if kind(l)!='none')
        kinds=[x for x in k]
        files.append((p,k))
        tot['files']+=1
        if not k: tot['no_endings']+=1
        elif len(k)==1: tot['uniform_'+kinds[0]]+=1
        else:
            tot['mixed']+=1
            secs=sections(ls); maj=k.most_common(1)[0][0]
            sk=[collections.Counter(kind(l) for l in s if kind(l)!='none') for s in secs]
            sk=[s for s in sk if s]
            tot['mixed_sections']+=sum(1 for s in sk if len(s)>1)
            tot['pure_sections_in_mixed']+=sum(1 for s in sk if len(s)==1)
            tot['pure_sections_minority']+=sum(1 for s in sk if len(s)==1 and next(iter(s))!=maj)
            tot['mixed_section_local' if all(len(s)==1 for s in sk) else 'mixed_intra_section']+=1
            print('MIXED',p,dict(k),'sections',len(sk),'mixedsecs',sum(1 for s in sk if len(s)>1))
        if k and kind(ls[-1])=='none': tot['no_final_newline']+=1
    print(name,dict(tot)); return files
def walk(root,exts=('.md','.rst','.markdown','.txt')):
    out=[]
    for d,ds,fs in os.walk(root):
        ds[:]=[x for x in ds if x not in('.git','target','third_party','.jj','node_modules')]
        out+=[os.path.join(d,f) for f in fs if f.endswith(exts)]
    return out

def harvest():
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import harvest as h
    c = collections.Counter()
    for m in h.messages():
        ls = lines(m.text.encode())
        k = collections.Counter(kind(l) for l in ls if kind(l) != 'none')
        key = (m.kind, m.role)
        c[key + ('messages',)] += 1
        if k.keys() & {'crlf', 'cr'}:
            c[key + ('mixed' if len(k) > 1 else 'uniform_' + next(iter(k)),)] += 1
    for k, v in sorted(c.items()):
        print(k, v)


if __name__ == '__main__':
    if sys.argv[1:2] == ['harvest']:
        harvest()
    else:
        for a in sys.argv[2:]:
            n, r = a.split('=')
            report(n, walk(r))
