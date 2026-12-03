"""Synthetic coordinates and isolated memory only; no GPS or live member data."""
import json
from fastapi import FastAPI
from fastapi.testclient import TestClient
import pytest
from server import nearby


@pytest.fixture
def service(monkeypatch):
    now=[1000.0]
    registry=nearby.Registry(lambda:now[0])
    monkeypatch.setattr(nearby,'registry',registry)
    app=FastAPI()
    @app.middleware('http')
    async def identity(request,call_next):
        # Stub only after the real authentication boundary: no production bypass.
        session=request.headers.get('x-test-session')
        owner=request.headers.get('x-test-owner','a')
        request.state.member={'owner':owner,'token_hash':session} if session else None
        return await call_next(request)
    nearby.attach(app)
    return TestClient(app),registry,now


def headers(owner='a',session=None):
    return {'x-test-session':session or owner,'x-test-owner':owner}


def start(client,owner='a',session=None):
    response=client.post('/api/nearby/start',json={'consent':True,'radar':True},headers=headers(owner,session))
    assert response.status_code==200
    return response.json()['lease']


def update(client,lease,owner='a',session=None,latitude=0.0004,longitude=0.0004):
    return client.post('/api/nearby/update',json={'lease':lease,'latitude':latitude,'longitude':longitude,'accuracy':30.0},headers=headers(owner,session))


@pytest.mark.parametrize('path',['start','update','stop'])
def test_guests_and_owner_key_do_not_get_proximity(service,path):
    client,_,_=service
    assert client.post('/api/nearby/'+path,json={}).status_code==403


def test_explicit_consent_and_bounded_body(service):
    client,registry,_=service
    for payload in ({'consent':False},{'consent':'yes'},{'consent':True,'owner':'other'}):
        assert client.post('/api/nearby/start',json=payload,headers=headers()).status_code in (400,422)
    assert client.post('/api/nearby/start',content=b'x'*1025,headers=headers()).status_code==413
    assert not registry.entries


def test_mutual_opt_in_only_coarse_groups_no_identity_or_location(service):
    client,registry,now=service
    a=start(client);b=start(client,'b')
    assert update(client,a).json()['nearby'] is False  # b has not supplied location
    result=update(client,b,'b',latitude=0.004).json()
    assert result['nearby'] is True and result['notify'] is True
    assert set(result)=={'nearby','notify','remaining_seconds','clusters','count'}
    assert result['count']==1
    assert result['clusters']==[{'band':1,'direction':4,'count':1}]
    assert registry.entries['a'].position==(0.0,0.0)
    now[0]+=30
    result=update(client,a)
    assert result.json()['notify'] is True
    assert result.headers['cache-control']=='no-store'
    assert 'latitude' not in result.text and 'session' not in result.text


def test_far_user_is_not_nearby(service):
    client,_,_=service
    a=start(client);b=start(client,'b')
    update(client,a)
    assert update(client,b,'b',latitude=1.0).json()['nearby'] is False


@pytest.mark.parametrize('field,value',[('latitude',91),('longitude',181),('accuracy',251),('accuracy',-1),('latitude','0'),('latitude',True)])
def test_invalid_location_never_echoes_inputs(service,field,value):
    client,registry,_=service
    lease=start(client)
    payload={'lease':lease,'latitude':0.0,'longitude':0.0,'accuracy':10.0,field:value}
    result=client.post('/api/nearby/update',json=payload,headers=headers())
    assert result.status_code==422 and set(result.json())=={'detail'}
    assert registry.entries['a'].position is None


def test_non_finite_location_rejected(service):
    client,registry,_=service;lease=start(client)
    result=client.post('/api/nearby/update',content=json.dumps({'lease':lease,'latitude':float('nan'),'longitude':0.0,'accuracy':10.0}),headers=headers())
    assert result.status_code==422 and 'NaN' not in result.text
    assert registry.entries['a'].position is None


def test_lease_is_bound_to_member_and_session(service):
    client,registry,_=service;a=start(client)
    assert update(client,a,'b').status_code==409
    assert update(client,a,session='different-session').status_code==409
    client.post('/api/nearby/stop',json={'lease':a},headers=headers('b'))
    assert 'a' in registry.entries
    client.post('/api/nearby/stop',json={'lease':a},headers=headers())
    assert 'a' not in registry.entries
    assert update(client,a).status_code==409


def test_stale_and_absolute_expiry_even_with_heartbeats(service):
    client,registry,now=service;a=start(client);update(client,a)
    now[0]+=90
    assert update(client,a).status_code==409
    assert not registry.entries
    a=start(client)
    for _ in range(29):
        now[0]+=30;assert update(client,a).status_code==200
    now[0]+=30
    assert update(client,a).status_code==409


def test_rate_limit_and_cooldown_survive_restart_of_sharing(service):
    client,registry,now=service;a=start(client);b=start(client,'b')
    update(client,a);assert update(client,b,'b').json()['notify'] is True
    assert update(client,b,'b').status_code==429
    assert client.post('/api/nearby/start',json={'consent':True,'radar':True},headers=headers('b')).status_code==429
    now[0]+=30
    client.post('/api/nearby/stop',json={'lease':b},headers=headers('b'))
    b=start(client,'b')
    assert update(client,b,'b').json()['notify'] is False
    for _ in range(20):
        now[0]+=30;update(client,a);result=update(client,b,'b')
    assert registry.alerts['b']>=1600


def test_old_tab_stop_does_not_delete_new_share_and_logout_removes(service):
    client,registry,now=service;a=start(client)
    now[0]+=11;new=start(client)
    client.post('/api/nearby/stop',json={'lease':a},headers=headers())
    assert registry.entries['a'].lease==new
    registry.logout('a');assert not registry.entries


def test_capacity_is_bounded_and_expired_memory_is_removed(service,monkeypatch):
    client,registry,now=service;monkeypatch.setattr(nearby,'CAPACITY',2)
    start(client);start(client,'b')
    assert client.post('/api/nearby/start',json={'consent':True,'radar':True},headers=headers('c')).status_code==503
    now[0]+=901;registry.purge()
    assert not registry.entries and not registry.starts and not registry.alerts
    assert start(client,'c')


def test_same_owner_never_detects_itself(service):
    client,_,_=service;a=start(client)
    assert update(client,a).json()['nearby'] is False


def test_antimeridian_distance_is_correct():
    assert nearby.distance((0,179.999),(0,-179.999))<300



def test_old_boolean_consent_never_enables_distance_direction(service):
    client,registry,_=service
    response=client.post('/api/nearby/start',json={'consent':True},headers=headers())
    assert response.status_code==409 and not registry.entries


@pytest.mark.parametrize('point,expected',[
    ((.006,0),0),((.0047,.0047),1),((0,.006),2),((-.0047,.0047),3),
    ((-.006,0),4),((-.0047,-.0047),5),((0,-.006),6),((.0047,-.0047),7)])
def test_compass_uses_fixed_north_and_eight_sectors(point,expected):
    assert nearby.sector((0,0),point)==expected
    other=nearby.Presence('synthetic','synthetic',100,0,position=point,accuracy=30)
    assert nearby.radar((0,0),30,[other])==[{'band':2,'direction':expected,'count':1}]


def test_distance_bands_coincident_fixes_and_accuracy_suppress_false_direction():
    points=[(0,0),(.001,0),(.0025,0),(.0045,0),(.008,0),(.02,0)]
    others=[nearby.Presence('test','test',100,0,position=point,accuracy=30) for point in points]
    result=nearby.radar((0,0),30,others)
    assert result==[{'band':0,'direction':None,'count':2}, {'band':0,'direction':0,'count':1},
                    {'band':1,'direction':0,'count':1},{'band':2,'direction':0,'count':1}]
    uncertain=nearby.Presence('test','test',100,0,position=(.0036,0),accuracy=250)
    assert nearby.radar((0,0),250,[uncertain])==[{'band':1,'direction':None,'count':1}]
    assert nearby.sector((0,179.998),(0,-179.998))==2
    assert nearby.sector((0,-179.998),(0,179.998))==6


def test_groups_are_aggregated_and_do_not_return_tracking_identifiers(service):
    client,_,now=service;a=start(client);b=start(client,'b');c=start(client,'c')
    update(client,a,latitude=0.0,longitude=0.0)
    update(client,b,'b',latitude=.004,longitude=0.0)
    update(client,c,'c',latitude=.004,longitude=0.0)
    now[0]+=30
    result=update(client,a,latitude=0.0,longitude=0.0).json()
    assert result['count']==2 and result['clusters']==[{'band':1,'direction':0,'count':2}]
    assert set(result['clusters'][0])=={'band','direction','count'}
    assert all(secret not in json.dumps(result) for secret in (a,b,c))
    client.post('/api/nearby/stop',json={'lease':b},headers=headers('b'))
    now[0]+=30
    assert update(client,a,latitude=0.0,longitude=0.0).json()['count']==1
    now[0]+=31
    result=update(client,a,latitude=0.0,longitude=0.0).json()
    assert result['count']==0 and result['clusters']==[]


@pytest.mark.parametrize('duration',[30*60,60*60,2*3600,3*3600,5*3600,10*3600,24*3600])
def test_selected_duration_sets_absolute_expiry(service,duration):
    client,registry,now=service
    response=client.post('/api/nearby/start',json={'consent':True,'radar':True,'duration':duration},headers=headers())
    assert response.status_code==200 and response.json()['duration_seconds']==duration
    lease=response.json()['lease']
    assert update(client,lease).json()['remaining_seconds']==duration
    for _ in range(duration//30-1):
        now[0]+=30;assert update(client,lease).status_code==200
    now[0]+=30
    assert update(client,lease).status_code==409


def test_while_open_has_no_deadline_but_still_expires_without_heartbeat(service):
    client,registry,now=service
    response=client.post('/api/nearby/start',json={'consent':True,'radar':True,'duration':0},headers=headers())
    assert response.status_code==200 and response.json()['duration_seconds'] is None
    lease=response.json()['lease']
    assert update(client,lease).json()['remaining_seconds'] is None
    now[0]+=25*3600
    assert update(client,lease).status_code==409  # no heartbeat for 90s
    assert not registry.entries


@pytest.mark.parametrize('duration',[60,16*60,25*3600,-1,'900',True])
def test_unlisted_duration_is_rejected(service,duration):
    client,registry,_=service
    response=client.post('/api/nearby/start',json={'consent':True,'radar':True,'duration':duration},headers=headers())
    assert response.status_code==422
    assert not registry.entries


def test_active_watch_updates_after_join_and_leave_without_new_location(service):
    client, registry, _ = service
    a = start(client)
    update(client, a)
    initial_seen = registry.entries['a'].seen
    empty = client.post('/api/nearby/watch', json={'lease': a}, headers=headers()).json()
    b = start(client, 'b')
    update(client, b, 'b')
    joined = client.post('/api/nearby/watch', json={'lease': a, 'revision': empty['revision']},
                         headers=headers()).json()
    assert joined['nearby'] and joined['revision'] != empty['revision']
    assert set(joined) == {'revision', 'nearby', 'clusters'}
    client.post('/api/nearby/stop', json={'lease': b}, headers=headers('b'))
    left = client.post('/api/nearby/watch', json={'lease': a, 'revision': joined['revision']},
                       headers=headers()).json()
    assert left == empty
    assert registry.entries['a'].seen == initial_seen
    assert client.post('/api/nearby/watch', json={'lease': a},
                       headers=headers('b')).status_code == 409
