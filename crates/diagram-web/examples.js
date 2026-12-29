/** The diagrams that the page offers. */
export const EXAMPLES = Object.freeze([
  { title: "PlantUML: sequence", source: `@startuml
title Order
actor User
box "Shop" #LightBlue
  participant Web
  database Stock
end box
User -> Web ++ : order
Web -> Web : check
alt in stock
  Web -> Stock : reserve
  Stock --> Web : **ok**
else sold out
  Web --> User : sorry
end
note right of Web : a //note//
Web --> User -- : done
@enduml` },
  { title: "PlantUML: class", source: `@startuml
abstract class Shape {
  # name : String
  + {abstract} area() : double
}
class Circle {
  - radius : double
  + area() : double
}
class Square {
  - side : double
  + area() : double
}
interface Drawable {
  + draw()
}
class Canvas
Shape <|-- Circle
Shape <|-- Square
Drawable <|.. Shape
Canvas "1" o-- "many" Shape : shows >
note bottom of Canvas : holds every shape
@enduml` },
  { title: "PlantUML: component", source: `@startuml
!theme plain
actor User
package "Backend" {
  component "Web" as W #LightBlue
  component "Worker" as K
  queue Jobs
  database Stock
}
User --> W : HTTPS
W -[#red,dashed]-> Stock : reads
W ..> Jobs : sends
Jobs --> K
K --> Stock : writes
@enduml` },
  { title: "PlantUML: state", source: `@startuml
[*] --> Idle
Idle --> Running : start
state Running {
  [*] --> Loading
  Loading --> Ready : loaded
  Ready --> Loading : reload
}
Running --> Idle : stop
Running --> [*] : fail
@enduml` },
  { title: "PlantUML: activity", source: `@startuml
start
:Read the file;
if (is it a diagram?) then (yes)
  fork
    :parse;
  fork again
    :load fonts;
  end fork
  :lay out;
  :draw;
else (no)
  :show the text;
endif
stop
@enduml` },
  { title: "PlantUML: Gantt", source: `@startgantt
Project starts 2026-01-05
[Design] requires 8 days
[Build] requires 12 days
[Build] starts at [Design]'s end
[Test] requires 5 days
[Test] starts at [Build]'s end
[Release] happens at [Test]'s end
[Design] is colored in LightBlue
saturday are closed
sunday are closed
@endgantt` },
  { title: "PlantUML: mind map", source: `@startmindmap
* Diagrams
** PlantUML
*** sequence
*** class
** DOT
*** clusters
left side
** Output
*** SVG
*** PNG
@endmindmap` },
  { title: "PlantUML: JSON", source: `@startjson
{
  "name": "demo",
  "languages": ["PlantUML", "DOT"],
  "web": { "worker": true, "java": false }
}
@endjson` },
  { title: "DOT: graph with clusters", source: `digraph pipeline {
  node [shape=box, style="rounded,filled", fillcolor=white]
  subgraph cluster_parse {
    label="Parse"; style=filled; color=lightgrey
    lexer -> parser -> model
  }
  subgraph cluster_draw {
    label="Draw"; color=blue
    layout -> scene -> svg
    scene -> png
  }
  source [shape=note]
  source -> lexer
  model -> layout [label="graph"]
  parser -> error [style=dashed, color=red]
  error [shape=octagon, color=red]
}` },
  { title: "DOT: records and ports", source: `digraph structs {
  rankdir=LR
  node [shape=record]
  list [label="<head> head|<tail> tail|length: 3"]
  a [label="{<value> 1|<next> next}"]
  b [label="{<value> 2|<next> next}"]
  c [label="{<value> 3|<next> null}"]
  list:head -> a:value
  a:next -> b:value
  b:next -> c:value
  list:tail -> c:value [style=dotted]
}` },
  { title: "DOT: right-angled edges", source: `digraph {
  splines=ortho
  nodesep=0.6
  node [shape=box, fontname="Helvetica"]
  boss -> { design build test }
  build -> { web app }
  test -> web
}` },
]);
