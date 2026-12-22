"""M02 actual table geometry, ownership and invalidation acceptance."""
import json
import unittest
from tools import gate, m01, m02


class SceneTests(unittest.TestCase):
    def test_rust_scene_acceptance(self):
        result=m01.command(['cargo','test','-p','nitro-domain','--test','scene','--locked','--offline','--','--nocapture'])
        self.assertIn('5 passed; 0 failed; 0 ignored',result['stdout'])
        print(result['stdout'])

    def test_golden_object_tree(self):
        fixture=m02.smoke()
        self.assertEqual(set(fixture['objects']),{'top','leg0','leg1','leg2','leg3'})
        self.assertEqual(len(fixture['rules']),4)

    def test_scene_schema(self):
        schema=gate.read_json(gate.ROOT/'fixtures/scene/scene-v1.schema.json')
        fixture=m02.smoke()
        self.assertEqual(set(schema['required']),set(fixture))
        self.assertFalse(schema['additionalProperties'])
        layer=schema['properties']['objects']['additionalProperties']
        self.assertEqual(set(layer['required']),set(fixture['objects']['top']))
        self.assertEqual(layer['properties']['geometry']['properties']['unit']['const'],'mm')

    def test_exact_replay(self):
        result=m02.benchmark()
        self.assertEqual(len(result['replay']['traces']),100)
        print(json.dumps(result))

    def test_schema_rejects_unrecognized_fields(self):
        # serde deny_unknown_fields is exercised by a malformed roundtrip in Rust;
        # the published schema must retain the same boundary at each object level.
        schema=gate.read_json(gate.ROOT/'fixtures/scene/scene-v1.schema.json')
        def visit(node):
            if isinstance(node,dict):
                if node.get('type')=='object' and 'properties' in node:self.assertIs(node.get('additionalProperties'),False)
                for value in node.values():visit(value)
            elif isinstance(node,list):
                for value in node:visit(value)
        visit(schema)
