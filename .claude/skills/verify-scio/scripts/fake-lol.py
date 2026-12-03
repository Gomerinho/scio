#!/usr/bin/env python3
import json, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
PORT=int(sys.argv[1]); LOCK=sys.argv[2]
open(LOCK,'w').write(f"LeagueClient:100:{PORT}:pw:http")
ST={'phase':'Lobby','t0':None,'speed':15,'ended':False,'eog':True,'ai':0,'hist':0,'gid':777}
def gt(): return 0 if ST['t0'] is None else (time.time()-ST['t0'])*ST['speed']+1
def pl(ch,team,pos,me,items,k=4,d=3,a=5,cs=150):
    n='Moi' if me else ch
    return {"championName":ch,"rawChampionName":"game_character_displayname_"+ch,"team":team,"position":pos,"level":11,"isDead":False,"respawnTimer":0.0,"riotId":n+"#EUW","riotIdGameName":n,"summonerName":n+"#EUW","scores":{"kills":k,"deaths":d,"assists":a,"creepScore":cs},"items":[{"itemID":i,"displayName":str(i),"count":1,"price":1000,"slot":s} for s,i in enumerate(items)],"summonerSpells":{"summonerSpellOne":{"displayName":"Saut éclair"},"summonerSpellTwo":{"displayName":"Embrasement"}}}
def live():
    t=gt(); mine=[1056]; en=[1056]; gold=500
    if t>400: mine+= [3802]; gold=300
    if t>700: en+=[6655]
    if t>820: gold=1900
    if t>1000: mine=[1056,6655]; gold=200
    if t>1200: en+=[3089]
    if t>1300: gold=2400
    if t>1500: mine+=[3157]; gold=100
    ev=[{"EventID":0,"EventName":"GameStart","EventTime":0.0}]
    def e(at,**k):
        if t>=at: ev.append({"EventID":len(ev),"EventTime":float(at),**k})
    e(500,EventName="HordeKill",KillerName="Moi"); e(505,EventName="HordeKill",KillerName="Moi"); e(510,EventName="HordeKill",KillerName="Moi")
    for x in (600,605,611): e(x,EventName="ChampionKill",KillerName="Syndra",VictimName="Moi")
    e(930,EventName="DragonKill",KillerName="Syndra",DragonType="Fire",Stolen="False")
    for x in (1290,1297,1303): e(x,EventName="ChampionKill",KillerName="Moi",VictimName="Syndra")
    e(1400,EventName="BaronKill",KillerName="Moi",Stolen="False")
    if ST['ended']: ev.append({"EventID":len(ev),"EventName":"GameEnd","EventTime":t,"Result":"Win"})
    return {"activePlayer":{"championStats":{"currentHealth":900,"maxHealth":1000.0},"currentGold":gold,"level":11,"riotId":"Moi#EUW","riotIdGameName":"Moi","summonerName":"Moi#EUW"},
     "allPlayers":[pl("Ahri","ORDER","MIDDLE",True,mine),pl("Jinx","ORDER","BOTTOM",False,[1055]),pl("Syndra","CHAOS","MIDDLE",False,en),pl("Vayne","CHAOS","BOTTOM",False,[1055])],
     "events":{"Events":ev},"gameData":{"gameMode":"CLASSIC","gameTime":t,"mapName":"Map11","mapNumber":11,"mapTerrain":"Default"}}
class H(BaseHTTPRequestHandler):
    def log_message(self,*a): pass
    def out(self,o,c=200):
        b=json.dumps(o).encode(); self.send_response(c); self.send_header('Content-Type','application/json'); self.send_header('Content-Length',str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_POST(self):
        n=int(self.headers.get('Content-Length',0)); raw=self.rfile.read(n).decode()
        if self.path.startswith('/v1'):
            ST['ai']+=1; open(LOCK+'.ai','w').write(raw); time.sleep(3)
            return self.out({"choices":[{"message":{"content":json.dumps({"lesson":"Dépense ton or avant le Dragon : rentre à 1 300 g."})}}]})
        return self.out({},404)
    def do_GET(self):
        p=self.path
        if p.startswith('/ctl/'):
            _,_,k,v=p.split('/'); ST[k]=json.loads(v) if v[0] in '0123456789tfn' else v
            if k=='start': ST['t0']=time.time(); ST['ended']=False; ST['phase']='InProgress'
            return self.out({**ST,'gt':gt()})
        if p.startswith('/liveclientdata'): return self.out(live()) if ST['t0'] else self.out({},404)
        if p.endswith('gameflow-phase'): return self.out(ST['phase'])
        if p=='/lol-gameflow/v1/session': return self.out({"gameData":{"queue":{"id":420,"gameMode":"CLASSIC"}}})
        if p=='/lol-champ-select/v1/session': return self.out({"localPlayerCellId":2,"myTeam":[{"cellId":2,"championId":103,"assignedPosition":"middle"}],"theirTeam":[{"cellId":7,"championId":134,"assignedPosition":"middle"}],"actions":[]})
        if p.endswith('eog-stats-block'):
            if not ST['eog']: return self.out({},404)
            return self.out({"gameId":ST['gid'],"gameLength":int(gt()),"gameMode":"CLASSIC","gameType":"MATCHED_GAME","queueType":"RANKED_SOLO_5x5","gameEndedInEarlySurrender":False,"localPlayer":{"championId":103,"stats":{"CHAMPIONS_KILLED":9,"NUM_DEATHS":3,"ASSISTS":8,"MINIONS_KILLED":200,"NEUTRAL_MINIONS_KILLED":12,"WIN":1}},"teams":[{"isPlayerTeam":True,"isWinningTeam":True},{"isPlayerTeam":False,"isWinningTeam":False}]})
        if p.startswith('/lol-match-history'):
            ST['hist']+=1; now=int(time.time()*1000)
            g=[{"gameId":i,"queueId":420,"gameCreation":now-86400000*(i+1),"gameDuration":1700,"gameMode":"CLASSIC","participants":[{"championId":c,"spell1Id":4,"spell2Id":14,"stats":{"win":w},"timeline":{"lane":l,"role":r}}]} for i,(c,w,l,r) in enumerate([(103,True,"MIDDLE","SOLO"),(103,False,"MIDDLE","SOLO"),(103,True,"MID","SOLO"),(222,True,"BOTTOM","DUO_CARRY"),(222,False,"BOTTOM","DUO_CARRY"),(134,True,"MIDDLE","SOLO")])]
            return self.out({"games":{"games":g}})
        return self.out({},404)
ThreadingHTTPServer(('127.0.0.1',PORT),H).serve_forever()
