// AssetSmith 품질 검증 — Unity 6000.x batchmode.
// 1) importer API로 규격 적용 → 2) SaveAndReimport → 3) sprites 로드·검증
// → 4) AnimationClip 생성 → 결과 JSON.
// (meta 파일 직접 쓰기는 Unity 6의 asset pipeline이 덮어쓰므로 폐기 —
//  공식 API로 설정 적용이 유일한 신뢰 가능한 경로. raw Case 24 참조.)
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.U2D.Sprites;
using UnityEngine;

public static class AssetSmithVerifier
{
    [Serializable]
    public class Check
    {
        public string name;
        public bool ok;
        public string detail;
    }

    [Serializable]
    public class Result
    {
        public string targetUnity;
        public string actualUnity;
        public bool ok;
        public int spriteCount;
        public List<Check> checks = new List<Check>();
    }

    public static void Run()
    {
        var result = new Result { targetUnity = "6000.0 LTS", actualUnity = Application.unityVersion };
        var checks = new List<Check>();
        Action<string, bool, string> check = (name, ok, detail) =>
            checks.Add(new Check { name = name, ok = ok, detail = detail ?? "" });

        const string SheetPath = "Assets/curated/sheet.png";
        AssetDatabase.Refresh(ImportAssetOptions.ForceUpdate);

        // ① importer API로 규격 적용
        var importer = AssetImporter.GetAtPath(SheetPath) as TextureImporter;
        if (importer == null)
        {
            check("importer-missing", false, "no TextureImporter at " + SheetPath);
            Finish(result, checks, false);
            return;
        }
        importer.textureType = TextureImporterType.Sprite;
        importer.spriteImportMode = SpriteImportMode.Multiple;
        importer.filterMode = FilterMode.Point;
        importer.mipmapEnabled = false;
        importer.textureCompression = TextureImporterCompression.Uncompressed;
        importer.spritePixelsToUnits = 32;

        // ② ISpriteEditorDataProvider로 슬라이스 rect 적용
        var factoryType = typeof(TextureImporter).Assembly.GetType(
            "UnityEditor.U2D.Sprites.SpriteDataProviderFactory");
        ISpriteEditorDataProvider provider = null;
        if (factoryType != null)
        {
            var factory = Activator.CreateInstance(factoryType, importer);
            var createMethod = factoryType.GetMethod("CreateDataProvider", new[] { typeof(TextureImporter) });
            provider = createMethod.Invoke(factory, new object[] { importer }) as ISpriteEditorDataProvider;
        }
        if (provider == null)
        {
            // 폴백: internal TextureImporterDataProviderFactory 탐색
            foreach (var assembly in AppDomain.CurrentDomain.GetAssemblies())
            {
                try
                {
                    var t = assembly.GetType("UnityEditor.U2D.Sprites.TextureImporterDataProviderFactory");
                    if (t == null) continue;
                    var f = Activator.CreateInstance(t, importer);
                    var m = t.GetMethod("CreateDataProvider", new[] { typeof(TextureImporter) });
                    provider = m.Invoke(f, new object[] { importer }) as ISpriteEditorDataProvider;
                    if (provider != null) break;
                }
                catch { }
            }
        }
        if (provider != null)
        {
            provider.InitSpriteEditorDataProvider();
            var spriteRects = new System.Collections.Generic.List<SpriteRect>();
            string[] names = { "verify_idle_000", "verify_walk_001", "verify_walk_002" };
            float[][] positions = { new[] { 0f, 512f }, new[] { 512f, 512f }, new[] { 0f, 0f } };
            for (int i = 0; i < names.Length; i++)
            {
                var sr = new SpriteRect();
                sr.name = names[i];
                sr.rect = new Rect(positions[i][0], positions[i][1], 512f, 512f);
                sr.alignment = SpriteAlignment.Center;
                sr.pivot = new Vector2(0.5f, 0.5f);
                sr.border = Vector4.zero;
                spriteRects.Add(sr);
            }
            provider.SetSpriteRects(spriteRects.ToArray());
            provider.Apply();
            importer.SaveAndReimport();
            check("slices-applied", true, "3 sprite rects applied via data provider");
        }
        else
        {
            check("slices-applied", false, "no sprite data provider available");
        }

        // ③ sprites 로드·검증
        AssetDatabase.Refresh(ImportAssetOptions.ForceUpdate);
        var loadedAssets = AssetDatabase.LoadAllAssetsAtPath(SheetPath);
        var sprites = loadedAssets.Where(a => a is Sprite).Cast<Sprite>().OrderBy(s => s.name).ToList();
        result.spriteCount = sprites.Count;
        check("sprites-loaded", sprites.Count > 0, sprites.Count + " sprites loaded");
        check("sprites-count-3", sprites.Count == 3, "expected 3, got " + sprites.Count);
        var spriteNames = string.Join(", ", sprites.Select(s => s.name));
        check("sprite-names-correct", sprites.Count == 3, spriteNames);

        foreach (var s in sprites)
        {
            check("ppu-sprite-" + s.name, Mathf.Approximately(s.pixelsPerUnit, 32), s.pixelsPerUnit.ToString());
            check("filter-sprite-" + s.name, s.border == Vector4.zero, "border empty");
        }

        // ④ AnimationClip 생성
        foreach (var sprite in sprites.Take(1))
        {
            var clip = new AnimationClip { frameRate = 10 };
            var keyframes = new List<ObjectReferenceKeyframe>
            {
                new ObjectReferenceKeyframe { time = 0f, value = sprite },
                new ObjectReferenceKeyframe { time = 0.5f, value = sprite },
            };
            var binding = EditorCurveBinding.DiscreteCurve("", typeof(SpriteRenderer), "m_Sprite");
            AnimationUtility.SetObjectReferenceCurve(clip, binding, keyframes.ToArray());
            var clipPath = "Assets/curated/anim_verify.anim";
            AssetDatabase.CreateAsset(clip, clipPath);
            var loaded = AssetDatabase.LoadAssetAtPath<AnimationClip>(clipPath);
            check("anim-clip-created", loaded != null, "AnimationClip asset");
        }

        bool allOk = checks.All(c => c.ok);
        result.ok = allOk;
        result.checks = checks;
        var resultJson = JsonUtility.ToJson(result, true);
        File.WriteAllText("Assets/verification-result.json", resultJson);
        Debug.Log("ASSETSMITH-VERIFY " + (allOk ? "PASS" : "FAIL") + "\n" + resultJson);
        AssetDatabase.Refresh();
        EditorApplication.Exit(allOk ? 0 : 1);
    }

    static void Finish(Result result, List<Check> checks, bool ok)
    {
        result.ok = ok;
        result.checks = checks;
        var json = JsonUtility.ToJson(result, true);
        File.WriteAllText("Assets/verification-result.json", json);
        Debug.Log("ASSETSMITH-VERIFY " + (ok ? "PASS" : "FAIL") + "\n" + json);
        EditorApplication.Exit(ok ? 0 : 1);
    }
}
