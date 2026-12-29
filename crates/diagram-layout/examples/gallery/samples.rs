//! Graphs that show one feature each, and a few larger ones.

pub const SAMPLES: &[(&str, &str)] = &[
    (
        "clusters",
        "
        cluster c0 label=process_1 : a0 a1 a2 a3
        cluster c1 label=process_2 : b0 b1 b2 b3
        node start ellipse
        node end 60x36 diamond
        edge a0 a1
        edge a1 a2
        edge a2 a3
        edge b0 b1
        edge b1 b2
        edge b2 b3
        edge start a0
        edge start b0
        edge a1 b3
        edge b2 a3
        edge a3 a0
        edge a3 end
        edge b3 end",
    ),
    (
        "states",
        "
        node start 14x14 ellipse
        node stop 18x18 ellipse
        edge start Idle
        edge Idle Running label=start
        edge Running Idle label=pause
        edge Running Running label=tick
        edge Running Failed label=error
        edge Failed Idle label=reset
        edge Running Done label=finished
        edge Done stop
        edge Idle stop label=quit
        edge Idle Idle label=wait",
    ),
    (
        "classes",
        "
        node Shape 130x90
        node Circle 110x60
        node Square 120x74
        node Polygon 120x50
        node Canvas 140x110
        node Style 90x50
        node Point 80x50
        edge Shape Circle
        edge Shape Square
        edge Shape Polygon
        edge Canvas Shape label=draws tail=1 head=*
        edge Shape Style label=uses tail=* head=0..1
        edge Polygon Point tail=1 head=3..*
        edge Circle Point label=centre tail=1 head=1
        edge Canvas Style tail=1 head=*",
    ),
    (
        "nested",
        "
        cluster cloud label=Cloud : gateway
        cluster vpc in=cloud label=Private_network : db cache
        cluster app in=vpc label=Application : api worker queue
        cluster empty in=cloud label=Reserved
        cluster office label=Office : laptop printer
        node user ellipse
        edge user gateway
        edge user laptop
        edge laptop gateway label=https
        edge laptop printer
        edge gateway api
        edge api db label=sql
        edge api cache
        edge api queue
        edge queue worker
        edge worker db
        edge worker gateway label=callback",
    ),
    (
        "left_to_right",
        "
        set LR
        cluster c label=Build_pipeline : compile test package
        node source ellipse
        edge source compile label=push
        edge compile test
        edge test package label=passed
        edge test source label=failed
        edge package deploy
        edge deploy monitor
        edge monitor source label=alert
        edge test test label=retry",
    ),
    (
        "ports",
        "
        set LR
        node rec 60x90 port:a=aim(0,-30) port:b=aim(0,0) port:c=aim(0,30)
        node left 60x90 port:x=aim(0,-30) port:y=aim(0,30)
        node n 60x40 port:n=north port:s=south port:e=east port:w=west
        node m 60x40 port:n=north port:s=south port:e=east port:w=west
        edge left:x rec:a
        edge left:y rec:c
        edge left:x rec:b
        edge rec:a n:w
        edge rec:c m:n
        edge rec:b m:s
        edge n:n z
        edge n:s z
        edge m:w z
        edge m:e z",
    ),
    (
        "flat",
        "
        rank same a b c d
        edge a b label=next
        edge b c
        edge a d label=skips
        edge c a
        edge c d label=x
        edge c d label=yy
        edge top a
        edge top d
        edge b low
        edge c low",
    ),
    (
        "parallel",
        "
        edge a b
        edge a b
        edge b a
        edge b c label=one
        edge b c label=two
        edge c b label=three
        edge a d
        edge d c
        edge a a
        edge a a",
    ),
    (
        "tree",
        "
        edge root a
        edge root b
        edge root c
        edge a a1
        edge a a2
        edge a a3
        edge b b1
        edge c c1
        edge c c2
        edge c2 deep1
        edge c2 deep2
        edge b1 wide_node_name_here
        edge b1 w2",
    ),
    (
        "ortho",
        "
        set ortho
        cluster c label=Core : b c d
        node a 120x40
        edge a b
        edge a c
        edge a d
        edge a e
        edge b f
        edge c f label=yes
        edge d f
        edge e f
        edge a f
        edge f a label=again
        edge c c
        edge d e",
    ),
    (
        "polyline",
        "
        set polyline
        edge a b
        edge a c
        edge b d
        edge c d
        edge a e
        edge d f
        edge e f
        edge a f
        edge a f label=far
        edge f f",
    ),
    (
        "straight",
        "
        set straight
        edge a b
        edge a b
        edge b c label=text
        edge a c
        edge c d tail=1 head=n
        edge a d",
    ),
    (
        "long_edges",
        "
        edge a b
        edge b c
        edge c d
        edge d e
        edge e f
        edge a f
        edge a e
        edge b f
        edge a d
        edge g d
        edge a g
        edge g f label=around
        edge f b",
    ),
    (
        "cluster_edges",
        "
        cluster one label=One : a b c
        cluster two label=Two : x y
        cluster three bottom=Three : p q
        edge a b
        edge a c
        edge x y
        edge p q
        edge c x ltail=one lhead=two
        edge b p lhead=three
        edge y q ltail=two
        edge a p ltail=one lhead=three label=all",
    ),
    (
        "use_cases",
        "
        set LR
        cluster shop label=Shop : browse checkout pay refund track
        node browse 90x40 ellipse
        node checkout 100x40 ellipse
        node pay 80x40 ellipse
        node refund 90x40 ellipse
        node track 90x40 ellipse
        node customer 50x70
        node clerk 50x70
        node bank 50x70
        edge customer browse
        edge customer checkout
        edge customer track
        edge checkout pay label=include
        edge clerk refund
        edge refund pay label=extend
        edge pay bank",
    ),
    (
        "ranks",
        "
        rank source begin
        rank sink finish
        rank same p1 p2 p3
        rank max late
        edge begin p1
        edge p1 q1
        edge p2 q1
        edge p3 q2
        edge q1 r
        edge q2 r min=2
        edge r finish
        edge late finish
        edge finish p3
        edge lone p2",
    ),
    (
        "directions",
        "
        set BT
        cluster c label=Upward : a b
        edge a b label=up tail=t head=h
        edge a c
        edge c d
        edge b d
        edge d d",
    ),
];
