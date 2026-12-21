"""Post-traitement C23 R2 sans lecture du jeu ni attente de carte.

L'identité de la tâche est la génération de liste enregistrée par HNH.
Le premier consommateur OBSERVÉ est un envoi HNH, pas une lecture GPU.
Les timestamps du collecteur indiquent la publication et ne sont jamais
soustraits des marques monotones de la sonde.
"""
import csv
from collections import Counter, defaultdict
from decode_chain import Chain, COLUMNS, FIELDS, CpuSonde

# Conserver des tuples compacts plutôt que deux millions de dictionnaires CSV.
_FIELDS = {name: ('horloge_us','fil','ticket',*cols.split()) for name,cols in FIELDS.values()}
_INDEX = {name: {k:i for i,k in enumerate(fields)} for name,fields in _FIELDS.items()}
_ROLES = dict(zip(_FIELDS, ('depot','prise','fin_fifo','vidange','presentation','attente_traduction',
                           'resolution_liste','volume','partie','resolution_lot','dependance',
                           'envoi','preparation','execution','constat_retour')))
class _Event:
    __slots__=('kind','v')
    def __init__(self,row):
        self.kind=row['evenement']
        self.v=tuple(row.get(k) for k in _FIELDS[self.kind])
    def __getitem__(self,k):
        if k=='evenement':return self.kind
        return self.v[_INDEX[self.kind][k]]
    def get(self,k,default=None):
        try:return self[k]
        except KeyError:return default

def _source(tr):
    stream=getattr(tr,'chain_spool',None)
    if stream is None:
        yield from tr.tables.get('cpu_chaine',())
        return
    stream.flush()
    at=stream.tell()
    try:
        stream.seek(0)
        rd=csv.reader(stream)
        if tuple(next(rd,()))!=COLUMNS:raise ValueError('colonnes')
        for cells in rd:
            if len(cells)!=len(COLUMNS):raise ValueError('ligne')
            yield {k:(v if k=='evenement' else int(v)) for k,v in zip(COLUMNS,cells) if v}
    finally:stream.seek(at)

def _c27(commandes):
    results={}
    for c in commandes:
        if not c.get('ticket'):continue
        key=(c['submission_id'],c['fence'])
        if key in results:results[key]=None
        else:results[key]=(c['ticket'],c['lists'],c['elapsed_ns'])
    return results

def _consumer(chain):
    # Une partie de liste hôte est nommée par génération. Ne jamais associer
    # sur la seule proximité des dates ou sur le seul numéro de soumission.
    out=defaultdict(set)
    for sid,refs in chain.runs.items():
        send=chain.events['envoi'].get(sid)
        for i,r in refs.items():
            if not r:continue
            owners=chain.owners.get((r['liste_hote'],r['liste']),())
            for owner in owners:
                key=(owner,r['liste'])
                out[key].add(sid if send and i<send['listes'] and len(owners)==1 else None)
    return out

def _first(chain,candidates,published):
    if not candidates or None in candidates:return None
    choices=[chain.events['envoi'][sid] for sid in candidates]
    if any(v['pret_us'] is None or v['emis_us'] is None or
           not published<=v['pret_us']<=v['emis_us'] for v in choices):return None
    x=min(choices,key=lambda v:v['emis_us'])
    # Des plages d'envoi concomitantes sur des files différentes n'ont
    # aucun ordre prouvé. L'égalité à la microseconde reste ambiguë.
    if any(v is not x and v['pret_us']<=x['emis_us'] for v in choices):return None
    return x

def _enrich(row,send,chain,c27,deps):
    sid=send['submission_id']
    prep=chain.events['preparation'].get(sid)
    marks=send['prepare_us']
    row.update(submission_id=sid,ticket_envoi=send['ticket'],file=send['file'],fence=send['fence'],
               expediteur=send['fil'],pret_envoi_us=send['pret_us'],emis_us=send['emis_us'],
               dependances_observees=deps.get((sid,send['file']),0))
    if (prep and prep['fil']==send['fil'] and prep['ticket']==send['ticket'] and
        prep['debut_prep_us'] is not None and marks is not None and
        prep['debut_prep_us']<=marks<=send['pret_us']):
        row.update(debut_prep_us=prep['debut_prep_us'],prepare_us=marks)
    gpu=chain.events['retour_gpu'].get(sid)
    if (gpu and (gpu['file'],gpu['fence'])==(send['file'],send['fence'])
        and gpu['constate_us'] is not None and gpu['constate_us']>=send['emis_us']):
        row['constate_us']=gpu['constate_us']
    sample=c27.get((sid,send['fence']))
    if send['ticket'] and sample and sample[:2]==(send['ticket'],send['listes']):
        row['duree_c27_ns']=sample[-1]

def _empty(status,n,errors):
    return dict(statut=status,evenements=n,anomalies=errors,listes=0,consommateurs_observes=0,
                lots_attendus=0,derniers_confirmes=0,associations_impossibles=0,
                horloge='Instant relatif au processus, ns tronquées en µs, précision effective inconnue',
                consommateur='premier envoi hôte observé',ressources_physiques='non mesuré',
                premier_acces_gpu='non mesuré',cpu_par_tache='non mesuré')

def export(tr,commandes,rows):
    """Appeler avant la fermeture du spool. Les lignes brutes restent intactes."""
    chain=Chain()
    session=None
    roles=Counter();deps=Counter();missing=Counter()
    n=errors=0
    previous=(0,-1)
    stream=_source(tr)
    try:
        for record in stream:
            n+=1
            if session is None:session=record['session']
            seq=(record['packet'],record['ligne'])
            if (not session or session!=record['session'] or record.get('pertes',0) or record.get('manquants',0) or
                seq not in ((previous[0]+1,0),(previous[0],previous[1]+1)) or
                any(type(v)!=int or not 0<=v<2**64 for k,v in record.items() if k!='evenement' and v is not None)):
                errors+=1
                break
            previous=seq
            e=_Event(record)
            role=_ROLES[e.kind]
            roles[e['fil'],role]+=1
            if e.kind=='liste':
                for action in ('producteur','fermeture','traducteur'):
                    roles[e[action],action]+=1
                if not e['ticket']:missing['liste_sans_ticket']+=1
            elif e.kind=='attente' and e['liste'] is None:missing['attente_sans_liste']+=1
            elif e.kind=='dependance' and e['submission_id']:
                deps[e['submission_id'],e['file']]+=1
            chain.add(e)
    except (ValueError,TypeError,KeyError,IndexError,csv.Error):
        errors+=1
    finally:stream.close()
    errors+=chain.invalid
    errors+=sum(int(getattr(m,'rejected',0)) for m in getattr(tr,'modules',()) if isinstance(m,CpuSonde))
    errors+=sum(tr.lost.get(key,0) for key in ('troncature_chaine','chaine_evenements_ou_paquets','CpuSonde','fin_incomplete'))
    if getattr(tr,'chain_count',n)!=n:errors+=1
    if errors or not n:return _empty('partiel' if errors else 'absent',n,errors)
    diag=_empty('partiel',n,0)
    # Les rôles proviennent d'une tâche. L'ordinal de la sonde n'est jamais
    # assimilé au TID ni à l'ordinal windows dans cpu_par_fil.
    rows(4,'cpu_roles_taches',[dict(session=session,fil=k[0],role=k[1],evenements=v)
                               for k,v in sorted(roles.items())])
    consumer=_consumer(chain)
    c27=_c27(commandes)
    links=[]
    batches={r['ticket']:r for r in chain.batches(True)}
    for ticket,b in batches.items():
        b['session']=session
        if b['appels']:
            diag['lots_attendus']+=1
            if b['derniere_liste'] is not None:diag['derniers_confirmes']+=1
            else:missing['dernier_non_confirme']+=1
    if batches:rows(4,'cpu_lots_r2',list(batches.values()))
    for t,arr in chain.lists.items():
        b=batches.get(t)
        take=chain.events['prise'].get(t);queued=chain.events['mise_en_file'].get(t)
        for pos,r in arr.items():
            rec=r['liste']
            row=dict(session=session,ticket=t,tache_liste=rec,position=pos,producteur=r['producteur'],
                     debut_liste_us=r['debut_liste_us'],fermeture=r['fermeture'],demande_us=r['demande_us'],
                     traducteur=r['traducteur'],publication_us=r['publication_us'],resolution_us=r['horloge_us'],
                     en_file_us=None,prise_us=None,travailleur=None,dernier_traducteur_confirme=None,
                     cycle_moteur=None,commandes=None,octets_flux=None,submission_id=None,ticket_envoi=None,
                     file=None,fence=None,expediteur=None,debut_prep_us=None,prepare_us=None,pret_envoi_us=None,
                     emis_us=None,dependances_observees=None,duree_c27_ns=None,constate_us=None,
                     ressource_physique_prete_us=None,premier_acces_gpu_us=None)
            if (b and b['file_us'] is not None and b['file_us']>=0 and queued and take
                and r['fil']==take['fil'] and take['horloge_us']<=r['horloge_us']):
                row.update(en_file_us=queued['en_file_us'],prise_us=take['horloge_us'],
                           travailleur=take['fil'],cycle_moteur=b['cycle_moteur'])
                if b['derniere_liste']==rec and sum(v['liste']==rec for v in arr.values())==1:
                    row['dernier_traducteur_confirme']=b['traducteur']
            else:missing['fifo_non_reliee']+=1
            volume=chain.volumes.get((t,pos))
            if volume and volume['liste']==rec:
                row.update(commandes=volume['commandes'],octets_flux=volume['mots64']*8)
            send=_first(chain,consumer.get((t,rec)),r['publication_us'])
            if send:
                _enrich(row,send,chain,c27,deps)
                diag['consommateurs_observes']+=1
            else:missing['premier_envoi_inconnu']+=1
            links.append(row)
    if links:rows(4,'cpu_chemins_r2',links)
    diag['listes']=len(links)
    diag['associations_impossibles']=sum(missing.values())
    diag['limites']=dict(missing)
    diag['chemins_hote']=sum(r['en_file_us'] is not None and r['debut_prep_us'] is not None and r['emis_us'] is not None for r in links)
    if diag['chemins_hote']:diag['statut']='mesuré'
    return diag