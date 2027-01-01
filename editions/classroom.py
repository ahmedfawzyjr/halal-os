#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Classes, rosters, assignments, grades, class discussion, exams and the
activity view.

Activity exists only for devices the school owns, during the school hours of
the policy, and only as minutes for each listed app: no screens, addresses,
keystrokes or messages. The student sees the same numbers as the teacher, and
who looked at them.
"""

import csv
import io
import json
import math
import time
from datetime import date
from typing import Dict, List, Optional

import curriculum
from audit_log import AuditLog
from database import Database, identifier, text_field

SCHEMA = """
CREATE TABLE IF NOT EXISTS students (id TEXT PRIMARY KEY, name TEXT NOT NULL, email TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS classes (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, teacher TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS members (class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE, student_id TEXT NOT NULL REFERENCES students(id), PRIMARY KEY (class_id, student_id));
CREATE TABLE IF NOT EXISTS assignments (id INTEGER PRIMARY KEY, class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE, title TEXT NOT NULL,
    body TEXT NOT NULL, due_on TEXT, max_score REAL NOT NULL);
CREATE TABLE IF NOT EXISTS grades (assignment_id INTEGER NOT NULL REFERENCES assignments(id) ON DELETE CASCADE, student_id TEXT NOT NULL, score REAL NOT NULL,
    comment TEXT NOT NULL DEFAULT '', PRIMARY KEY (assignment_id, student_id));
CREATE TABLE IF NOT EXISTS posts (id INTEGER PRIMARY KEY, class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE, author TEXT NOT NULL,
    body TEXT NOT NULL, at REAL NOT NULL, removed_by TEXT);
CREATE TABLE IF NOT EXISTS courses (id INTEGER PRIMARY KEY, class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE, content TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS lessons_done (course_id INTEGER NOT NULL REFERENCES courses(id) ON DELETE CASCADE, student_id TEXT NOT NULL, week INTEGER NOT NULL,
    PRIMARY KEY (course_id, student_id, week));
CREATE TABLE IF NOT EXISTS exams (id INTEGER PRIMARY KEY, class_id INTEGER NOT NULL REFERENCES classes(id) ON DELETE CASCADE, title TEXT NOT NULL,
    domains TEXT NOT NULL, starts_at REAL NOT NULL, ends_at REAL NOT NULL);
CREATE TABLE IF NOT EXISTS activity (student_id TEXT NOT NULL, device TEXT NOT NULL, day TEXT NOT NULL, app TEXT NOT NULL, minutes INTEGER NOT NULL,
    PRIMARY KEY (student_id, device, day, app));
CREATE TABLE IF NOT EXISTS activity_views (student_id TEXT NOT NULL, viewer TEXT NOT NULL, at REAL NOT NULL);
"""
ACTIVITY_DAYS = 30


def _rows(text: str, needed: List[str]) -> List[Dict[str, str]]:
    if len(text) > 2_000_000:
        raise ValueError("the file is too large")
    reader = csv.DictReader(io.StringIO(text.lstrip("\ufeff")))
    missing = [c for c in needed if c not in (reader.fieldnames or [])]
    if missing:
        raise ValueError(f"the CSV has no column {missing}")
    rows = list(reader)
    if len(rows) > 20000:
        raise ValueError("at most 20000 rows")
    return rows


def _cell(value: object) -> str:
    """A spreadsheet must not read a name as a formula."""
    text = str(value)
    return "'" + text if text[:1] in ("=", "+", "-", "@", "\t", "\r") else text


class Classroom:
    def __init__(self, database: Database, audit: AuditLog):
        self.database, self.audit = database, audit
        database.add_schema(SCHEMA)

    # --- Access -----------------------------------------------------------------------
    def check_access(self, who: Dict[str, object], class_id: int, teach: bool = True) -> None:
        """Admins reach every class, teachers their own, students (read and discuss only) the ones they are in."""
        with self.database.connect() as db:
            row = db.execute("SELECT teacher FROM classes WHERE id=?", (class_id,)).fetchone()
            member = who["role"] == "student" and db.execute("SELECT 1 FROM members WHERE class_id=? AND student_id=?", (class_id, who["student_id"])).fetchone()
        if row is None:
            raise LookupError("class not found")
        if who["role"] == "admin" or (who["role"] == "teacher" and row["teacher"] == who["name"]) or (member and not teach):
            return
        raise PermissionError("this is not your class")

    # --- Roster --------------------------------------------------------------------------
    def create_class(self, actor: str, name: str, teacher: str) -> int:
        with self.database.connect() as db:
            if db.execute("SELECT 1 FROM classes WHERE name=?", (name,)).fetchone():
                raise ValueError("a class with this name exists")
            number = db.execute("INSERT INTO classes (name, teacher) VALUES (?,?)", (text_field(name, 100, "name"), identifier(teacher, "teacher"))).lastrowid
        self.audit.append(actor, "class.create", str(number), {"name": name, "teacher": teacher})
        return int(number)

    def classes(self, who: Dict[str, object]) -> List[Dict[str, object]]:
        with self.database.connect() as db:
            rows = [dict(r) for r in db.execute("SELECT c.*, COUNT(m.student_id) AS students FROM classes c LEFT JOIN members m ON m.class_id=c.id GROUP BY c.id ORDER BY c.name")]
            mine = {r["class_id"] for r in db.execute("SELECT class_id FROM members WHERE student_id=?", (who.get("student_id"),))}
        return [r for r in rows if who["role"] in ("admin", "auditor") or r["teacher"] == who["name"] or r["id"] in mine]

    def import_roster(self, actor: str, class_id: int, text: str) -> Dict[str, object]:
        """CSV with the columns student_id, name and, if wanted, email. Adds to the class; nobody is removed."""
        added, rejected = 0, []
        with self.database.connect() as db:
            for n, r in enumerate(_rows(text, ["student_id", "name"]), 2):
                try:
                    student, name, email = identifier(r["student_id"], "student_id"), text_field(r["name"], 200, "name"), text_field(r.get("email"), 200, "email", False)
                except ValueError as e:
                    rejected.append({"line": n, "reason": str(e)})
                    continue
                db.execute("INSERT INTO students VALUES (?,?,?) ON CONFLICT (id) DO UPDATE SET name=excluded.name, email=excluded.email", (student, name, email))
                added += db.execute("INSERT OR IGNORE INTO members VALUES (?,?)", (class_id, student)).rowcount
        self.audit.append(actor, "class.import_roster", str(class_id), {"added": added, "rejected": len(rejected)})
        return {"added": added, "rejected": rejected}

    def roster(self, class_id: int) -> List[Dict[str, object]]:
        with self.database.connect() as db:
            return [dict(r) for r in db.execute("SELECT s.* FROM students s JOIN members m ON m.student_id=s.id WHERE m.class_id=? ORDER BY s.name", (class_id,))]

    def remove_member(self, actor: str, class_id: int, student: str) -> None:
        with self.database.connect() as db:
            if not db.execute("DELETE FROM members WHERE class_id=? AND student_id=?", (class_id, student)).rowcount:
                raise LookupError("not in this class")
        self.audit.append(actor, "class.remove_member", str(class_id), {"student": student})

    # --- Assignments and grades --------------------------------------------------------------
    def add_assignment(self, actor: str, class_id: int, title: str, body: str = "", due_on: Optional[str] = None, max_score: float = 100) -> int:
        top = float(max_score)
        if not math.isfinite(top) or not 0 < top <= 10000:
            raise ValueError("max_score must be between 0 and 10000")
        due = date.fromisoformat(due_on).isoformat() if due_on else None
        with self.database.connect() as db:
            number = db.execute("INSERT INTO assignments (class_id, title, body, due_on, max_score) VALUES (?,?,?,?,?)",
                                (class_id, text_field(title, 200, "title"), text_field(body, 20000, "body", False), due, top)).lastrowid
        self.audit.append(actor, "assignment.add", str(number), {"class": class_id})
        return int(number)

    def assignments(self, class_id: int, student: Optional[str] = None) -> List[Dict[str, object]]:
        """With `student`, each row also has that student's own grade."""
        with self.database.connect() as db:
            rows = [dict(r) for r in db.execute("SELECT * FROM assignments WHERE class_id=? ORDER BY due_on IS NULL, due_on, id", (class_id,))]
            if student:
                for r in rows:
                    g = db.execute("SELECT score, comment FROM grades WHERE assignment_id=? AND student_id=?", (r["id"], student)).fetchone()
                    r["grade"] = dict(g) if g else None
        return rows

    def grade(self, actor: str, class_id: int, assignment: int, student: str, score: float, comment: str = "") -> None:
        value = float(score)
        with self.database.connect() as db:
            row = db.execute("SELECT max_score FROM assignments WHERE id=? AND class_id=?", (assignment, class_id)).fetchone()
            if row is None:
                raise LookupError("assignment not found")
            if not math.isfinite(value) or not 0 <= value <= row["max_score"]:
                raise ValueError(f"the score must be between 0 and {row['max_score']:g}")
            if not db.execute("SELECT 1 FROM members WHERE class_id=? AND student_id=?", (class_id, student)).fetchone():
                raise LookupError("the student is not in this class")
            db.execute("INSERT OR REPLACE INTO grades VALUES (?,?,?,?)", (assignment, student, value, text_field(comment, 2000, "comment", False)))
        self.audit.append(actor, "grade.set", str(assignment), {"student": student})

    def import_grades(self, actor: str, class_id: int, assignment: int, text: str) -> Dict[str, object]:
        """CSV with the columns student_id, score and, if wanted, comment."""
        done, rejected = 0, []
        for n, r in enumerate(_rows(text, ["student_id", "score"]), 2):
            try:
                self.grade(actor, class_id, assignment, str(r["student_id"]).strip(), float(r["score"]), r.get("comment") or "")
                done += 1
            except (ValueError, LookupError) as e:
                rejected.append({"line": n, "reason": str(e)})
        return {"imported": done, "rejected": rejected}

    def export_grades(self, class_id: int) -> str:
        """One line for each student, one column for each assignment."""
        tasks, out = self.assignments(class_id), io.StringIO()
        writer = csv.writer(out)
        writer.writerow(["student_id", "name"] + [_cell(t["title"]) for t in tasks])
        with self.database.connect() as db:
            marks = {(r["assignment_id"], r["student_id"]): r["score"] for r in db.execute("SELECT g.* FROM grades g JOIN assignments a ON a.id=g.assignment_id WHERE a.class_id=?", (class_id,))}
        for s in self.roster(class_id):
            writer.writerow([_cell(s["id"]), _cell(s["name"])] + [f"{marks[(t['id'], s['id'])]:g}" if (t["id"], s["id"]) in marks else "" for t in tasks])
        return out.getvalue()

    # --- Discussion ---------------------------------------------------------------------------------
    def post(self, author: str, class_id: int, body: str) -> int:
        with self.database.connect() as db:
            return int(db.execute("INSERT INTO posts (class_id, author, body, at) VALUES (?,?,?,?)", (class_id, author, text_field(body, 5000, "body"), time.time())).lastrowid)

    def posts(self, class_id: int, after: int = 0) -> List[Dict[str, object]]:
        with self.database.connect() as db:
            rows = [dict(r) for r in db.execute("SELECT * FROM posts WHERE class_id=? AND id>? ORDER BY id LIMIT 200", (class_id, after))]
        return [{**r, "body": None} if r["removed_by"] else r for r in rows]

    def remove_post(self, actor: str, class_id: int, post: int) -> None:
        with self.database.connect() as db:
            if not db.execute("UPDATE posts SET removed_by=? WHERE id=? AND class_id=? AND removed_by IS NULL", (actor, post, class_id)).rowcount:
                raise LookupError("post not found")
        self.audit.append(actor, "post.remove", str(post))

    # --- Courses -----------------------------------------------------------------------------------------
    def add_course(self, actor: str, class_id: int, course: str, weeks: int = 0, juz: int = 30) -> int:
        content = curriculum.build(course, weeks, juz)
        with self.database.connect() as db:
            number = db.execute("INSERT INTO courses (class_id, content) VALUES (?,?)", (class_id, json.dumps(content, ensure_ascii=False))).lastrowid
        self.audit.append(actor, "course.add", str(number), {"class": class_id, "course": course})
        return int(number)

    def courses(self, class_id: int, student: Optional[str] = None) -> List[Dict[str, object]]:
        with self.database.connect() as db:
            rows = [{"id": r["id"], **json.loads(r["content"])} for r in db.execute("SELECT * FROM courses WHERE class_id=? ORDER BY id", (class_id,))]
            for r in rows:
                done: Dict[str, List[int]] = {}
                for d in db.execute("SELECT student_id, week FROM lessons_done WHERE course_id=? AND (? IS NULL OR student_id=?) ORDER BY week", (r["id"], student, student)):
                    done.setdefault(d["student_id"], []).append(d["week"])
                r["done"] = done.get(student, []) if student else done
        return rows

    def finish_lesson(self, class_id: int, course: int, student: str, week: int, done: bool = True) -> None:
        with self.database.connect() as db:
            row = db.execute("SELECT content FROM courses WHERE id=? AND class_id=?", (course, class_id)).fetchone()
            if row is None or not 1 <= week <= json.loads(row["content"])["weeks"]:
                raise LookupError("lesson not found")
            if not db.execute("SELECT 1 FROM members WHERE class_id=? AND student_id=?", (class_id, student)).fetchone():
                raise LookupError("the student is not in this class")
            db.execute("INSERT OR IGNORE INTO lessons_done VALUES (?,?,?)" if done else "DELETE FROM lessons_done WHERE course_id=? AND student_id=? AND week=?", (course, student, week))

    # --- Exams ----------------------------------------------------------------------------------------------
    def start_exam(self, actor: str, class_id: int, title: str, domains: List[str], minutes: int) -> int:
        from exam_mode import check_domain

        if not isinstance(domains, list) or not 1 <= len(domains) <= 50 or not 1 <= int(minutes) <= 600:
            raise ValueError("an exam needs 1 to 50 domains and 1 to 600 minutes")
        allowed, now = [check_domain(d) for d in domains], time.time()
        if self.exam(class_id):
            raise ValueError("an exam is already running in this class")
        with self.database.connect() as db:
            number = db.execute("INSERT INTO exams (class_id, title, domains, starts_at, ends_at) VALUES (?,?,?,?,?)",
                                (class_id, text_field(title, 200, "title"), json.dumps(allowed), now, now + int(minutes) * 60)).lastrowid
        self.audit.append(actor, "exam.start", str(number), {"class": class_id, "minutes": minutes, "domains": allowed})
        return int(number)

    def exam(self, class_id: Optional[int]) -> Optional[Dict[str, object]]:
        with self.database.connect() as db:
            row = db.execute("SELECT * FROM exams WHERE class_id=? AND ends_at > ? ORDER BY id DESC LIMIT 1", (class_id, time.time())).fetchone()
        return {**dict(row), "domains": json.loads(row["domains"])} if row else None

    def stop_exam(self, actor: str, class_id: int) -> None:
        with self.database.connect() as db:
            if not db.execute("UPDATE exams SET ends_at=? WHERE class_id=? AND ends_at>?", (time.time(), class_id, time.time())).rowcount:
                raise LookupError("no exam is running")
        self.audit.append(actor, "exam.stop", str(class_id))

    # --- Activity ---------------------------------------------------------------------------------------------
    def record_activity(self, device: Dict[str, object], policy: Dict[str, object], day: str, minutes: Dict[str, int]) -> None:
        """Totals of one day from a device. Refused for any device the school does not own."""
        wanted = policy.get("activity") or {}
        if device["ownership"] != "school" or not device["student_id"] or not wanted.get("enabled"):
            raise PermissionError("activity is only kept for school devices whose policy has it switched on")
        labels = set((wanted.get("apps") or {}).values())
        if date.fromisoformat(day) > date.fromordinal(date.today().toordinal() + 1) or not isinstance(minutes, dict) or set(minutes) - labels:
            raise ValueError("only listed apps can be reported")
        with self.database.connect() as db:
            for app, value in minutes.items():
                if not 0 <= int(value) <= 1440:
                    raise ValueError("minutes out of range")
                db.execute("INSERT OR REPLACE INTO activity VALUES (?,?,?,?,?)", (device["student_id"], device["id"], day, app, int(value)))
            db.execute("DELETE FROM activity WHERE day < ?", (date.fromordinal(date.today().toordinal() - ACTIVITY_DAYS).isoformat(),))

    def activity(self, who: Dict[str, object], student: str) -> Dict[str, object]:
        """The student, and a teacher of one of the student's classes, get the same answer. Each view is recorded."""
        own = who["role"] == "student" and who["student_id"] == student
        with self.database.connect() as db:
            teaches = who["role"] == "teacher" and db.execute("SELECT 1 FROM members m JOIN classes c ON c.id=m.class_id WHERE m.student_id=? AND c.teacher=?", (student, who["name"])).fetchone()
            if not own and not teaches:
                raise PermissionError("only the student and their teachers can see this")
            if not own:
                db.execute("INSERT INTO activity_views VALUES (?,?,?)", (student, who["name"], time.time()))
            rows = [dict(r) for r in db.execute("SELECT day, app, SUM(minutes) AS minutes FROM activity WHERE student_id=? GROUP BY day, app ORDER BY day DESC, app", (student,))]
            views = [dict(r) for r in db.execute("SELECT viewer, at FROM activity_views WHERE student_id=? ORDER BY at DESC LIMIT 100", (student,))]
        if not own:
            self.audit.append(str(who["name"]), "activity.view", student)
        return {"student": student, "days": rows, "viewed_by": views, "kept_days": ACTIVITY_DAYS,
                "collected": "Minutes for each app on the school's list, on school devices, during school hours. Nothing else."}
