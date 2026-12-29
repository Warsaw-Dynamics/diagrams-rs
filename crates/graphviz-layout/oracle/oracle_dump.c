/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/

/* Writes the state of a layout after each stage as JSON to the file named by GV_ORACLE_DUMP. Included by
 * lib/gvc/gvlayout.c of a patched Graphviz 16.1.0; the format is described in tools/layout-oracle.
 *
 * It only reads. In particular it never calls aggetrec(), which moves the record it finds to the front. */

#include <common/htmltable.h>
#include <common/render.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static FILE *out;
static bool is_comma_due;
static unsigned graph_count;
static bool is_component_open;
static unsigned component_count;
static int *node_index, *edge_index; /* AGSEQ to position in the input, -1 for objects made by the layout */
static size_t node_seqs, edge_seqs;

/* JSON */

static void comma(void) {
  if (is_comma_due)
    fputc(',', out);
  is_comma_due = false;
}

static void open_value(char bracket) {
  comma();
  fputc(bracket, out);
}

static void close_value(char bracket) {
  fputc(bracket, out);
  is_comma_due = true;
}

static void put_integer(long value) {
  comma();
  fprintf(out, "%ld", value);
  is_comma_due = true;
}

static void put_number(double value) {
  comma();
  if (isfinite(value))
    fprintf(out, "%.17g", value);
  else
    fprintf(out, "\"%s\"", isnan(value) ? "nan" : value > 0 ? "inf" : "-inf");
  is_comma_due = true;
}

static void put_word(const char *word) {
  comma();
  fputs(word, out);
  is_comma_due = true;
}

static void put_bool(bool value) { put_word(value ? "true" : "false"); }

static size_t utf8_length(const unsigned char *s) {
  static const uint32_t smallest[] = {0, 0, 0x80, 0x800, 0x10000};
  const size_t length = s[0] < 0x80 ? 1 : s[0] >> 5 == 6 ? 2 : s[0] >> 4 == 14 ? 3 : s[0] >> 3 == 30 ? 4 : 0;
  if (length < 2)
    return length;
  uint32_t code = s[0] & (0x7f >> length);
  for (size_t i = 1; i < length; i++) {
    if (s[i] >> 6 != 2)
      return 0;
    code = code << 6 | (s[i] & 0x3f);
  }
  const bool is_valid = code >= smallest[length] && code <= 0x10ffff && (code < 0xd800 || code > 0xdfff);
  return is_valid ? length : 0;
}

static bool is_utf8(const char *text) {
  for (const unsigned char *s = (const unsigned char *)text; *s;) {
    const size_t length = utf8_length(s);
    if (length == 0)
      return false;
    s += length;
  }
  return true;
}

static void put_text(const char *text) {
  comma();
  fputc('"', out);
  for (const unsigned char *s = (const unsigned char *)text; *s; s++) {
    if (*s == '"' || *s == '\\')
      fprintf(out, "\\%c", *s);
    else if (*s < 0x20 || *s == 0x7f)
      fprintf(out, "\\u%04x", *s);
    else
      fputc(*s, out);
  }
  fputc('"', out);
  is_comma_due = true;
}

static void put_key(const char *key) {
  put_text(key);
  fputc(':', out);
  is_comma_due = false;
}

/* A string: "text", or {"hex": ...} when it is not UTF-8, or null. */
static void put_string(const char *text) {
  if (text == NULL) {
    put_word("null");
    return;
  }
  if (is_utf8(text)) {
    put_text(text);
    return;
  }
  open_value('{');
  put_key("hex");
  comma();
  fputc('"', out);
  for (const unsigned char *s = (const unsigned char *)text; *s; s++)
    fprintf(out, "%02x", *s);
  fputc('"', out);
  close_value('}');
}

static void put_char(char value) {
  const char text[] = {value, '\0'};
  put_text(value > 0x20 && value < 0x7f ? text : "");
}

static void put_point(pointf p) {
  open_value('[');
  put_number(p.x);
  put_number(p.y);
  close_value(']');
}

static void put_box(boxf b) {
  open_value('[');
  put_number(b.LL.x);
  put_number(b.LL.y);
  put_number(b.UR.x);
  put_number(b.UR.y);
  close_value(']');
}

static void integer_field(const char *key, long value) {
  put_key(key);
  put_integer(value);
}

static void number_field(const char *key, double value) {
  put_key(key);
  put_number(value);
}

static void bool_field(const char *key, bool value) {
  put_key(key);
  put_bool(value);
}

static void string_field(const char *key, const char *value) {
  put_key(key);
  put_string(value);
}

static void point_field(const char *key, pointf value) {
  put_key(key);
  put_point(value);
}

static void box_field(const char *key, boxf value) {
  put_key(key);
  put_box(value);
}

static void open_field(const char *key, char bracket) {
  put_key(key);
  open_value(bracket);
}

/* The input graph */

static bool has_record(void *obj, const char *name) {
  Agrec_t *const first = ((Agobj_t *)obj)->data;
  Agrec_t *record = first;
  while (record != NULL) {
    if (strcmp(record->name, name) == 0)
      return true;
    record = record->next;
    if (record == first)
      break;
  }
  return false;
}

static int find_index(const int *index, size_t count, size_t seq) { return seq < count ? index[seq] : -1; }

/* A node of the input by its position; a node the layout made by its name. */
static void put_node(node_t *n) {
  const int index = find_index(node_index, node_seqs, AGSEQ(n));
  if (index >= 0)
    put_integer(index);
  else
    put_string(agnameof(n));
}

/* The input edge behind an edge of the layout, or null. */
static void put_edge(edge_t *e) {
  while (e != NULL && ED_to_orig(e) != NULL && ED_edge_type(e) != NORMAL)
    e = ED_to_orig(e);
  const int index = e == NULL || ED_edge_type(e) != NORMAL ? -1 : find_index(edge_index, edge_seqs, AGSEQ(e));
  if (index >= 0)
    put_integer(index);
  else
    put_word("null");
}

static int compare_edges(const void *a, const void *b) {
  const uint64_t left = AGSEQ(*(edge_t *const *)a), right = AGSEQ(*(edge_t *const *)b);
  return (left > right) - (left < right);
}

/* The edges of g in creation order. */
static edge_t **list_edges(graph_t *g, size_t *count) {
  edge_t **const edges = calloc((size_t)agnedges(g) + 1, sizeof(edge_t *));
  if (edges == NULL)
    abort();
  *count = 0;
  for (node_t *n = agfstnode(g); n; n = agnxtnode(g, n))
    for (edge_t *e = agfstout(g, n); e; e = agnxtout(g, e))
      edges[(*count)++] = e;
  qsort(edges, *count, sizeof(edge_t *), compare_edges);
  return edges;
}

static int *new_index(size_t count) {
  int *const index = malloc((count + 1) * sizeof(int));
  if (index == NULL)
    abort();
  for (size_t i = 0; i <= count; i++)
    index[i] = -1;
  return index;
}

static void index_input(graph_t *g) {
  free(node_index);
  free(edge_index);
  size_t count;
  edge_t **const edges = list_edges(g, &count);
  edge_seqs = count == 0 ? 0 : (size_t)AGSEQ(edges[count - 1]) + 1;
  edge_index = new_index(edge_seqs);
  for (size_t i = 0; i < count; i++)
    edge_index[AGSEQ(edges[i])] = (int)i;
  free(edges);
  node_t *const last = aglstnode(g);
  node_seqs = last == NULL ? 0 : (size_t)AGSEQ(last) + 1;
  node_index = new_index(node_seqs);
  int next = 0;
  for (node_t *n = agfstnode(g); n; n = agnxtnode(g, n))
    node_index[AGSEQ(n)] = next++;
}

static void put_attribute_value(char *value) {
  if (!aghtmlstr(value)) {
    put_string(value);
    return;
  }
  open_value('{');
  string_field("html", value);
  close_value('}');
}

/* In the order of declaration, which decides what a symbol of one graph finds in another. */
static void declarations_field(const char *key, graph_t *g, int kind) {
  open_field(key, '[');
  int count = 0;
  for (Agsym_t *a = agnxtattr(g, kind, NULL); a; a = agnxtattr(g, kind, a))
    count++;
  for (int id = 0; id < count; id++) {
    Agsym_t *a = agnxtattr(g, kind, NULL);
    while (a != NULL && a->id != id)
      a = agnxtattr(g, kind, a);
    if (a == NULL)
      continue;
    open_value('[');
    put_string(a->name);
    put_attribute_value(a->defval);
    close_value(']');
  }
  close_value(']');
}

/* The attributes of obj that differ from the root graph's defaults. */
static void attributes_field(graph_t *g, int kind, void *obj) {
  open_field("attrs", '{');
  for (Agsym_t *a = agnxtattr(g, kind, NULL); a; a = agnxtattr(g, kind, a)) {
    char *const value = agget(obj, a->name);
    if (value == NULL || (strcmp(value, a->defval) == 0 && !aghtmlstr(value) == !aghtmlstr(a->defval)))
      continue;
    put_key(a->name);
    put_attribute_value(value);
  }
  close_value('}');
}

static void put_subgraphs(graph_t *root, graph_t *g) {
  open_field("subgraphs", '[');
  for (graph_t *sub = agfstsubg(g); sub; sub = agnxtsubg(sub)) {
    open_value('{');
    string_field("name", agnameof(sub));
    attributes_field(root, AGRAPH, sub);
    open_field("nodes", '[');
    for (node_t *n = agfstnode(sub); n; n = agnxtnode(sub, n))
      put_node(n);
    close_value(']');
    open_field("edges", '[');
    size_t count;
    edge_t **const edges = list_edges(sub, &count);
    for (size_t i = 0; i < count; i++)
      put_integer(find_index(edge_index, edge_seqs, AGSEQ(edges[i])));
    free(edges);
    close_value(']');
    put_subgraphs(root, sub);
    close_value('}');
  }
  close_value(']');
}

static void put_input(graph_t *g) {
  open_field("input", '{');
  string_field("name", agnameof(g));
  bool_field("directed", agisdirected(g));
  bool_field("strict", agisstrict(g));
  declarations_field("graph_attrs", g, AGRAPH);
  declarations_field("node_attrs", g, AGNODE);
  declarations_field("edge_attrs", g, AGEDGE);
  open_field("nodes", '[');
  for (node_t *n = agfstnode(g); n; n = agnxtnode(g, n)) {
    open_value('{');
    string_field("name", agnameof(n));
    attributes_field(g, AGNODE, n);
    close_value('}');
  }
  close_value(']');
  open_field("edges", '[');
  size_t count;
  edge_t **const edges = list_edges(g, &count);
  for (size_t i = 0; i < count; i++) {
    open_value('{');
    put_key("tail");
    put_node(agtail(edges[i]));
    put_key("head");
    put_node(aghead(edges[i]));
    string_field("key", agnameof(edges[i]));
    attributes_field(g, AGEDGE, edges[i]);
    close_value('}');
  }
  free(edges);
  close_value(']');
  put_subgraphs(g, g);
  close_value('}');
}

/* Labels and shapes */

/* An empty line of a plain label: storeline sets only these, the rest is what the allocation held. */
static void put_empty_line(const textspan_t *span) {
  open_value('{');
  string_field("text", "");
  number_field("height", span->size.y);
  put_key("just");
  put_char(span->just);
  close_value('}');
}

static void put_span(const textspan_t *span) {
  open_value('{');
  string_field("text", span->str);
  point_field("size", span->size);
  number_field("yoffset_layout", span->yoffset_layout);
  number_field("yoffset_centerline", span->yoffset_centerline);
  put_key("just");
  put_char(span->just);
  if (span->font != NULL) {
    string_field("fontname", span->font->name);
    number_field("fontsize", span->font->size);
    integer_field("flags", span->font->flags);
  }
  close_value('}');
}

static void put_html(const htmllabel_t *label);

static void html_data_fields(const htmldata_t *data) {
  box_field("box", data->box);
  string_field("port", data->port);
  integer_field("space", data->space);
  integer_field("border", data->border);
  integer_field("pad", data->pad);
  integer_field("sides", data->sides);
}

static void html_table_fields(const htmltbl_t *table) {
  html_data_fields(&table->data);
  integer_field("rows", (long)table->row_count);
  integer_field("columns", (long)table->column_count);
  open_field("cells", '[');
  for (htmlcell_t **cell = table->cells; cell != NULL && *cell != NULL; cell++) {
    open_value('{');
    integer_field("row", (*cell)->row);
    integer_field("column", (*cell)->col);
    html_data_fields(&(*cell)->data);
    put_key("child");
    put_html(&(*cell)->child);
    close_value('}');
  }
  close_value(']');
}

static void html_text_fields(const htmltxt_t *text) {
  box_field("box", text->box);
  bool_field("simple", text->simple);
  open_field("lines", '[');
  for (size_t i = 0; i < text->nspans; i++) {
    const htextspan_t *const line = &text->spans[i];
    open_value('{');
    number_field("width", line->size);
    number_field("baseline", line->lfsize);
    put_key("just");
    put_char(line->just);
    open_field("spans", '[');
    for (size_t j = 0; j < line->nitems; j++)
      put_span(&line->items[j]);
    close_value(']');
    close_value('}');
  }
  close_value(']');
}

static void put_html(const htmllabel_t *label) {
  open_value('{');
  switch (label->kind) {
  case HTML_TBL:
    string_field("kind", "table");
    html_table_fields(label->u.tbl);
    break;
  case HTML_TEXT:
    string_field("kind", "text");
    html_text_fields(label->u.txt);
    break;
  case HTML_IMAGE:
    string_field("kind", "image");
    box_field("box", label->u.img->box);
    break;
  default:
    string_field("kind", "none");
    break;
  }
  close_value('}');
}

static void put_label_detail(const textlabel_t *label) {
  if (label->html) {
    open_field("detail", '{');
    put_key("html");
    if (label->u.html != NULL)
      put_html(label->u.html);
    else
      put_word("null");
    close_value('}');
    return;
  }
  open_field("detail", '{');
  open_field("spans", '[');
  for (size_t i = 0; i < label->u.txt.nspans; i++) {
    const textspan_t *const span = &label->u.txt.span[i];
    if (span->str == NULL || span->str[0] == '\0')
      put_empty_line(span);
    else
      put_span(span);
  }
  close_value(']');
  close_value('}');
}

static void size_label_field(const char *key, const textlabel_t *label) {
  if (label == NULL)
    return;
  open_field(key, '{');
  string_field("text", label->text);
  bool_field("is_html", label->html);
  string_field("fontname", label->fontname);
  number_field("fontsize", label->fontsize);
  point_field("dimen", label->dimen);
  point_field("space", label->space);
  put_key("valign");
  put_char(label->valign);
  put_label_detail(label);
  close_value('}');
}

static void place_label_field(const char *key, const textlabel_t *label) {
  if (label == NULL)
    return;
  open_field(key, '{');
  bool_field("is_set", label->set);
  if (label->set)
    point_field("pos", label->pos);
  point_field("dimen", label->dimen);
  point_field("space", label->space);
  close_value('}');
}

static void put_polygon(const polygon_t *polygon) {
  open_value('{');
  bool_field("is_regular", polygon->regular);
  integer_field("sides", (long)polygon->sides);
  integer_field("peripheries", (long)polygon->peripheries);
  number_field("orientation", polygon->orientation);
  number_field("distortion", polygon->distortion);
  number_field("skew", polygon->skew);
  open_field("vertices", '[');
  const size_t rings = polygon->peripheries < 1 ? 1 : polygon->peripheries;
  for (size_t i = 0; polygon->vertices != NULL && i < polygon->sides * rings; i++)
    put_point(polygon->vertices[i]);
  close_value(']');
  close_value('}');
}

static void put_record(const field_t *field) {
  open_value('{');
  point_field("size", field->size);
  box_field("box", field->b);
  string_field("port", field->id);
  bool_field("is_horizontal", field->LR);
  integer_field("sides", field->sides);
  size_label_field("label", field->lp);
  open_field("fields", '[');
  for (int i = 0; i < field->n_flds; i++)
    put_record(field->fld[i]);
  close_value(']');
  close_value('}');
}

static void put_shape_detail(node_t *n) {
  open_field("detail", '{');
  number_field("outline_width_in", ND_outline_width(n));
  number_field("outline_height_in", ND_outline_height(n));
  const shape_kind kind = shapeOf(n);
  if (kind == SH_RECORD) {
    put_key("record");
    put_record(ND_shape_info(n));
  }
  if (kind == SH_POLY || kind == SH_POINT) {
    put_key("polygon");
    put_polygon(ND_shape_info(n));
  }
  close_value('}');
}

/* Graphs and clusters */

static void border_field(graph_t *g) {
  open_field("border", '[');
  for (int i = 0; i < 4; i++)
    put_point(GD_border(g)[i]);
  close_value(']');
}

typedef void (*cluster_fields)(graph_t *cluster);

/* The clusters below g in GD_clust order, each before its own; parent is a position in this list or null. */
static int put_clusters(graph_t *g, int parent, int next, cluster_fields fields) {
  for (int i = 1; i <= GD_n_cluster(g); i++) {
    graph_t *const cluster = GD_clust(g)[i];
    const int own = next++;
    open_value('{');
    string_field("name", agnameof(cluster));
    put_key("parent");
    if (parent < 0)
      put_word("null");
    else
      put_integer(parent);
    fields(cluster);
    close_value('}');
    next = put_clusters(cluster, own, next, fields);
  }
  return next;
}

static void clusters_field(graph_t *g, cluster_fields fields) {
  open_field("clusters", '[');
  put_clusters(g, -1, 0, fields);
  close_value(']');
}

static void node_list_field(graph_t *g, void (*fields)(node_t *)) {
  open_field("nodes", '[');
  for (node_t *n = agfstnode(g); n; n = agnxtnode(g, n)) {
    if (!has_record(n, "Agnodeinfo_t"))
      continue;
    open_value('{');
    put_key("node");
    put_node(n);
    fields(n);
    close_value('}');
  }
  close_value(']');
}

static void edge_list_field(graph_t *g, void (*fields)(edge_t *)) {
  open_field("edges", '[');
  size_t count;
  edge_t **const edges = list_edges(g, &count);
  for (size_t i = 0; i < count; i++) {
    const int index = find_index(edge_index, edge_seqs, AGSEQ(edges[i]));
    if (index < 0 || !has_record(edges[i], "Agedgeinfo_t"))
      continue; /* fdp adds edges of its own */
    open_value('{');
    put_key("edge");
    put_integer(index);
    fields(edges[i]);
    close_value('}');
  }
  free(edges);
  close_value(']');
}

/* Stage init */

static void port_field(const char *key, const port *p) {
  open_field(key, '{');
  string_field("name", p->name);
  point_field("p", p->p);
  number_field("theta", p->theta);
  put_key("box");
  if (p->bp != NULL)
    put_box(*p->bp);
  else
    put_word("null");
  bool_field("defined", p->defined);
  bool_field("constrained", p->constrained);
  bool_field("clip", p->clip);
  bool_field("dyna", p->dyna);
  integer_field("order", p->order);
  integer_field("side", p->side);
  close_value('}');
}

static void init_node_fields(node_t *n) {
  string_field("shape", ND_shape(n) == NULL ? NULL : ND_shape(n)->name);
  number_field("width", INCH2PS(ND_width(n)));
  number_field("height", INCH2PS(ND_height(n)));
  number_field("width_in", ND_width(n));
  number_field("height_in", ND_height(n));
  number_field("lw", ND_lw(n));
  number_field("rw", ND_rw(n));
  number_field("ht", ND_ht(n));
  bool_field("has_port", ND_has_port(n));
  size_label_field("label", ND_label(n));
  size_label_field("xlabel", ND_xlabel(n));
  if (ND_shape(n) != NULL && ND_shape_info(n) != NULL)
    put_shape_detail(n);
}

static void init_edge_fields(edge_t *e) {
  integer_field("minlen", ED_minlen(e));
  integer_field("weight", ED_weight(e));
  integer_field("xpenalty", ED_xpenalty(e));
  integer_field("count", ED_count(e));
  bool_field("label_ontop", ED_label_ontop(e));
  port_field("tail_port", &ED_tail_port(e));
  port_field("head_port", &ED_head_port(e));
  size_label_field("label", ED_label(e));
  size_label_field("xlabel", ED_xlabel(e));
  size_label_field("tail_label", ED_tail_label(e));
  size_label_field("head_label", ED_head_label(e));
}

static void graph_fields(graph_t *g) {
  integer_field("nodesep", GD_nodesep(g));
  integer_field("ranksep", GD_ranksep(g));
  bool_field("exact_ranksep", GD_exact_ranksep(g));
  integer_field("rankdir", GD_rankdir2(g));
  integer_field("flags", GD_flags(g));
  integer_field("has_labels", GD_has_labels(g));
}

static void init_stage(graph_t *g) {
  graph_fields(g);
  integer_field("charset", GD_charset(g));
  number_field("quantum", GD_drawing(g)->quantum);
  number_field("dpi", GD_drawing(g)->dpi);
  integer_field("ratio_kind", GD_drawing(g)->ratio_kind);
  number_field("ratio", GD_drawing(g)->ratio);
  point_field("size", GD_drawing(g)->size);
  bool_field("landscape", GD_drawing(g)->landscape);
  size_label_field("label", GD_label(g));
  node_list_field(g, init_node_fields);
  edge_list_field(g, init_edge_fields);
}

/* Stage rank */

static void rank_node_fields(node_t *n) { integer_field("rank", ND_rank(n)); }

static void rank_edge_fields(edge_t *e) {
  integer_field("minlen", ED_minlen(e));
  integer_field("weight", ED_weight(e));
}

static void rank_range_fields(graph_t *g) {
  integer_field("min_rank", GD_minrank(g));
  integer_field("max_rank", GD_maxrank(g));
}

static void rank_cluster_fields(graph_t *g) {
  rank_range_fields(g);
  integer_field("label_pos", GD_label_pos(g));
  border_field(g);
  size_label_field("label", GD_label(g));
}

static void rank_stage(graph_t *g) {
  graph_fields(g);
  rank_range_fields(g);
  node_list_field(g, rank_node_fields);
  edge_list_field(g, rank_edge_fields);
  clusters_field(g, rank_cluster_fields);
}

/* Stages mincross and position */

/* What a place in a rank holds: "node" is an input node, "edge" the input edge that a virtual node belongs to,
 * "flat_label" the flat edge whose label the virtual node keeps free. */
static void item_fields(node_t *n) {
  if (ND_node_type(n) == NORMAL) {
    put_key("node");
    put_node(n);
    return;
  }
  if (ND_alg(n) != NULL) {
    put_key("flat_label");
    put_edge(ND_alg(n));
    return;
  }
  put_key("edge");
  put_edge(ND_out(n).size > 0 ? ND_out(n).list[0] : ND_in(n).size > 0 ? ND_in(n).list[0] : NULL);
  bool_field("has_label", ND_label(n) != NULL);
}

static void ranks_field(graph_t *g, void (*rank_fields)(rank_t *), void (*fields)(node_t *)) {
  open_field("ranks", '[');
  for (int r = GD_minrank(g); GD_rank(g) != NULL && r <= GD_maxrank(g); r++) {
    open_value('{');
    integer_field("rank", r);
    rank_fields(&GD_rank(g)[r]);
    open_field("items", '[');
    for (int i = 0; i < GD_rank(g)[r].n; i++) {
      open_value('{');
      item_fields(GD_rank(g)[r].v[i]);
      fields(GD_rank(g)[r].v[i]);
      close_value('}');
    }
    close_value(']');
    close_value('}');
  }
  close_value(']');
}

static void no_rank_fields(rank_t *rank) { (void)rank; }

static void order_field(node_t *n) { integer_field("order", ND_order(n)); }

/* Per rank of a cluster the order of its first node and the number of nodes. */
static void mincross_cluster_fields(graph_t *g) {
  rank_range_fields(g);
  open_field("spans", '[');
  for (int r = GD_minrank(g); GD_rank(g) != NULL && r <= GD_maxrank(g); r++) {
    open_value('[');
    put_integer(GD_rank(g)[r].n > 0 ? ND_order(GD_rank(g)[r].v[0]) : -1);
    put_integer(GD_rank(g)[r].n);
    close_value(']');
  }
  close_value(']');
}

static void mincross_stage(graph_t *g) {
  rank_range_fields(g);
  bool_field("has_flat_edges", GD_has_flat_edges(g));
  ranks_field(g, no_rank_fields, order_field);
  clusters_field(g, mincross_cluster_fields);
}

static void rank_height_fields(rank_t *rank) {
  number_field("ht1", rank->ht1);
  number_field("ht2", rank->ht2);
  number_field("pht1", rank->pht1);
  number_field("pht2", rank->pht2);
}

static void position_fields(node_t *n) {
  put_key("pos");
  put_point(ND_coord(n));
  number_field("lw", ND_lw(n));
  number_field("rw", ND_rw(n));
  number_field("ht", ND_ht(n));
}

static void position_cluster_fields(graph_t *g) {
  box_field("bb", GD_bb(g));
  number_field("ht1", GD_ht1(g));
  number_field("ht2", GD_ht2(g));
  border_field(g);
}

static void position_stage(graph_t *g) {
  graph_fields(g);
  rank_range_fields(g);
  position_cluster_fields(g);
  ranks_field(g, rank_height_fields, position_fields);
  clusters_field(g, position_cluster_fields);
}

/* Stage splines and the final layout */

static void put_bezier(const bezier *b) {
  open_value('{');
  integer_field("sflag", b->sflag);
  if (b->sflag)
    point_field("sp", b->sp);
  integer_field("eflag", b->eflag);
  if (b->eflag)
    point_field("ep", b->ep);
  open_field("points", '[');
  for (size_t i = 0; i < b->size; i++)
    put_point(b->list[i]);
  close_value(']');
  close_value('}');
}

static void spline_edge_fields(edge_t *e) {
  put_key("splines");
  if (ED_spl(e) == NULL) {
    put_word("null");
  } else {
    open_value('[');
    for (size_t i = 0; i < ED_spl(e)->size; i++)
      put_bezier(&ED_spl(e)->list[i]);
    close_value(']');
    box_field("bb", ED_spl(e)->bb);
  }
  place_label_field("label", ED_label(e));
  place_label_field("xlabel", ED_xlabel(e));
  place_label_field("tail_label", ED_tail_label(e));
  place_label_field("head_label", ED_head_label(e));
}

static void spline_node_fields(node_t *n) {
  put_key("pos");
  put_point(ND_coord(n));
  number_field("width", INCH2PS(ND_width(n)));
  number_field("height", INCH2PS(ND_height(n)));
  number_field("lw", ND_lw(n));
  number_field("rw", ND_rw(n));
  number_field("ht", ND_ht(n));
  place_label_field("label", ND_label(n));
  place_label_field("xlabel", ND_xlabel(n));
}

static void spline_cluster_fields(graph_t *g) {
  box_field("bb", GD_bb(g));
  place_label_field("label", GD_label(g));
}

static void spline_stage(graph_t *g) {
  spline_cluster_fields(g);
  node_list_field(g, spline_node_fields);
  edge_list_field(g, spline_edge_fields);
  clusters_field(g, spline_cluster_fields);
}

/* Entry points */

static void close_dump(void) {
  fputs("]}\n", out);
  if (fclose(out) != 0)
    fprintf(stderr, "oracle: cannot finish the dump\n");
}

static bool is_enabled(void) {
  static bool is_opened;
  if (!is_opened) {
    is_opened = true;
    const char *const file_name = getenv("GV_ORACLE_DUMP");
    if (file_name == NULL || *file_name == '\0')
      return false;
    out = fopen(file_name, "w");
    if (out == NULL) {
      fprintf(stderr, "oracle: cannot write %s\n", file_name);
      exit(3);
    }
    fputs("{\"format\":1,\"graphviz\":\"16.1.0\",\"graphs\":[", out);
    atexit(close_dump);
  }
  return out != NULL;
}

/* The graph as it was read, before graph_init() declares attributes of its own. */
static void oracle_begin_graph(graph_t *g, const char *engine) {
  if (!is_enabled())
    return;
  if (graph_count++ > 0)
    fputc(',', out);
  is_comma_due = false;
  is_component_open = false;
  component_count = 0;
  index_input(g);
  open_value('{');
  string_field("engine", engine);
  put_input(g);
  open_field("components", '[');
}

/* The end of one stage of dotLayout. A graph that is laid out in packed components has one component for each. */
void oracle_stage(graph_t *g, const char *stage);
void oracle_stage(graph_t *g, const char *stage) {
  if (!is_enabled())
    return;
  if (strcmp(stage, "init") == 0) {
    if (is_component_open)
      close_value('}');
    is_component_open = true;
    component_count++;
    open_value('{');
  }
  open_field(stage, '{');
  if (strcmp(stage, "init") == 0)
    init_stage(g);
  else if (strcmp(stage, "rank") == 0)
    rank_stage(g);
  else if (strcmp(stage, "mincross") == 0)
    mincross_stage(g);
  else if (strcmp(stage, "position") == 0)
    position_stage(g);
  else
    spline_stage(g);
  close_value('}');
}

/* The finished layout, after postprocessing. */
static void oracle_end_graph(graph_t *g) {
  if (!is_enabled())
    return;
  if (is_component_open)
    close_value('}');
  close_value(']');
  open_field("final", '{');
  integer_field("rankdir", GD_rankdir2(g));
  spline_stage(g);
  close_value('}');
  close_value('}');
}
