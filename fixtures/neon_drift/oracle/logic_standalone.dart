import 'dart:math';
import 'dart:io';

import 'game.dart';

String snapshot(RunnerGame g) => '${g.lane}|${g.score}|${g.lives}|${g.tick}|${g.paused}|${g.gameOver}|${g.objects.map((o) => "${o.lane}:${o.z}:${o.obstacle}").join(",")}';
TrackObject ob(int lane, double z, bool obstacle) => TrackObject(lane: lane, z: z, obstacle: obstacle);
const isEmpty = 'MATCH_EMPTY';
int failures=0;
void test(String name, void Function() fn) {
  try {fn(); print('PASS '+name);} catch(e) {failures++; print('FAIL '+name+': '+e.toString());}
}
void expect(Object? actual, Object? expected) {
  if(expected==isEmpty ? (actual is! Iterable || actual.isNotEmpty) : actual!=expected) {
    throw StateError('Expected $expected, actual $actual');
  }
}
void main() {
  test('01 initial state', () { final g=RunnerGame(); expect(snapshot(g), '1|0|3|0|false|false|'); });
  test('02 movement clamps', () { final g=RunnerGame(); g.moveLeft(); g.moveLeft(); expect(g.lane,0); for(int i=0;i<5;i++)g.moveRight(); expect(g.lane,2); });
  test('03 pause freezes entire state and movement', () { final g=RunnerGame(); g.objects.add(ob(1,3,false)); g.togglePause(); final s=snapshot(g); g.step(); g.moveLeft(); g.moveRight(); expect(snapshot(g),s); g.togglePause(); g.step(); expect(g.tick,1); expect(g.objects.single.z,2); });
  test('04 fixed advancement', () { final g=RunnerGame(); g.objects.add(ob(1,19,false)); for(int i=0;i<7;i++)g.step(); expect(g.objects.single.z,12); expect(g.tick,7); expect(g.score,0); });
  test('05 energy collision on exact boundary', () { final g=RunnerGame(); g.objects.add(ob(1,1,false)); g.step(); expect(g.score,10); expect(g.lives,3); expect(g.objects,isEmpty); g.step(); expect(g.score,10); });
  test('06 barrier on exact boundary', () { final g=RunnerGame(); g.objects.add(ob(1,1,true)); g.step(); expect(g.lives,2); expect(g.score,0); expect(g.objects,isEmpty); });
  test('07 off-lane objects removed without effects', () { final g=RunnerGame(); g.objects.addAll([ob(0,0.2,true),ob(2,1,false)]); g.step(); expect(g.lives,3); expect(g.score,0); expect(g.objects,isEmpty); });
  test('08 multiple simultaneous crossings processed', () { final g=RunnerGame(); g.objects.addAll([ob(0,0,true),ob(1,0.4,false),ob(1,1,false),ob(1,1,true),ob(2,1,false)]); g.step(); expect(g.objects,isEmpty); expect(g.score,20); expect(g.lives,2); });
  test('09 death clamps lives and freezes state', () { final g=RunnerGame(); g.objects.addAll(List.generate(5, (_) => ob(1,1,true))); g.step(); expect(g.lives,0); expect(g.gameOver,true); expect(g.objects,isEmpty); final s=snapshot(g); g.step(); g.moveLeft(); g.moveRight(); g.togglePause(); expect(snapshot(g),s); });
  test('10 spawn schedule and RNG', () { final g=RunnerGame(seed:19); final r=Random(19); for(int i=1;i<=40;i++){ g.step(); if(i%20==0){ final last=g.objects.last; expect(last.z,40); expect(last.lane,r.nextInt(3)); expect(last.obstacle,r.nextBool()); } else if (i<20) {expect(g.objects,isEmpty);} } });
  test('11 restart deterministic', () { final g=RunnerGame(seed:17); for(int i=0;i<40;i++)g.step(); final a=snapshot(g); g.restart(); expect(snapshot(g),'1|0|3|0|false|false|'); for(int i=0;i<40;i++)g.step(); expect(snapshot(g),a); });
  test('12 start resets paused and seeded state', () { final g=RunnerGame(seed:9); g.moveLeft(); for(int i=0;i<20;i++)g.step(); g.togglePause(); g.start(); expect(snapshot(g),'1|0|3|0|false|false|'); for(int i=0;i<20;i++)g.step(); final fresh=RunnerGame(seed:9); for(int i=0;i<20;i++)fresh.step(); expect(snapshot(g),snapshot(fresh)); });
  test('13 no spawn on game-over tick', () { final g=RunnerGame(); for(int i=0;i<19;i++)g.step(); g.objects.addAll(List.generate(3, (_) => ob(1,1,true))); g.step(); expect(g.tick,20); expect(g.objects,isEmpty); expect(g.gameOver,true); });
  test('14 seed replay under scripted inputs', () { final a=RunnerGame(seed:8); final b=RunnerGame(seed:8); for(int i=0;i<160;i++){if(i%11==0){a.moveLeft();b.moveLeft();} if(i%7==0){a.moveRight();b.moveRight();} a.step();b.step(); expect(snapshot(a),snapshot(b));}});
  exit(failures==0?0:1);
}
