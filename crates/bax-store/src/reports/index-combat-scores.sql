-- Official reports omit zero-valued counters. A score omitted alongside a positive count is unknown.
WITH players AS (
    SELECT COALESCE(p.value ->> '$.Id', CAST(p.key AS INTEGER)) AS id, p.value AS data
    FROM json_each(CASE WHEN json_valid(?2) THEN ?2 END, '$.matchInfo.Data') p
    WHERE p.type = 'object' AND (p.value ->> '$.Id' IS NOT NULL
          OR CAST(CAST(p.key AS INTEGER) AS TEXT) = trim(p.key))
)
UPDATE report_player_units AS i SET destruction_score = CASE
    WHEN json_type(p.data, '$.DestructionScore') = 'integer' AND (p.data ->> '$.DestructionScore') >= 0
        THEN p.data ->> '$.DestructionScore'
    WHEN json_type(p.data, '$.DestructionScore') IS NULL AND (json_type(p.data, '$.Destruction') IS NULL
         OR (json_type(p.data, '$.Destruction') = 'integer' AND i.kills = 0)) THEN 0 END,
    loss_score = CASE
    WHEN json_type(p.data, '$.LossesScore') = 'integer' AND (p.data ->> '$.LossesScore') >= 0
        THEN p.data ->> '$.LossesScore'
    WHEN json_type(p.data, '$.LossesScore') IS NULL AND (json_type(p.data, '$.Losses') IS NULL
         OR (json_type(p.data, '$.Losses') = 'integer' AND i.losses = 0)) THEN 0 END
FROM players p WHERE i.match_id = ?1 AND typeof(p.id) = 'integer' AND i.player_id = p.id
